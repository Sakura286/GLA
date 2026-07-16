use std::fs::File;
use std::io::Write;
use std::path::Path;

use gla_dictionary::{ImportError, ImportLimits, YomitanImporter};
use zip::write::SimpleFileOptions;

fn write_zip(path: &Path, members: &[(&str, &str)]) {
    let file = File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in members {
        writer.start_file(*name, options).unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    writer.finish().unwrap();
}

fn digest(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path).unwrap();
    let value = Sha256::digest(bytes);
    value.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn valid_multi_bank_import_preserves_plain_text_and_deduplicates_exact_rows() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("dictionary.zip");
    let row = r#"["猫","ねこ","common","n",10,["猫",{"type":"text","text":"家猫"}],1,"animal"]"#;
    write_zip(
        &path,
        &[
            (
                "index.json",
                r#"{"title":"Synthetic","revision":"1","format":3,"sourceLanguage":"ja","targetLanguage":"zh","attribution":"Project fixture"}"#,
            ),
            ("term_bank_1.json", &format!("[{row}]")),
            (
                "term_bank_2.json",
                &format!("[{row},[\"犬\",\"いぬ\",null,\"n\",5,[\"狗\"],2,\"animal\"]]"),
            ),
        ],
    );

    let dictionary = YomitanImporter::new(ImportLimits::default())
        .inspect(&path, &digest(&path))
        .unwrap();
    assert_eq!(dictionary.title(), "Synthetic");
    assert_eq!(dictionary.entries().len(), 2);
    assert_eq!(dictionary.entries()[0].glosses(), &["猫", "家猫"]);
    assert_eq!(dictionary.entries()[1].term(), "犬");
}

#[test]
fn missing_duplicate_or_unknown_schema_index_is_actionable() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing.zip");
    write_zip(&missing, &[("term_bank_1.json", "[]")]);
    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&missing, &digest(&missing)),
        Err(ImportError::MissingIndex)
    ));

    let unsupported = directory.path().join("unsupported.zip");
    write_zip(
        &unsupported,
        &[
            ("index.json", r#"{"title":"x","revision":"1","format":4}"#),
            ("term_bank_1.json", "[]"),
        ],
    );
    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&unsupported, &digest(&unsupported)),
        Err(ImportError::UnsupportedFormat(4))
    ));
}

#[test]
fn paths_members_and_expansion_are_rejected_before_content_is_trusted() {
    let directory = tempfile::tempdir().unwrap();
    let traversal = directory.path().join("traversal.zip");
    write_zip(
        &traversal,
        &[
            ("index.json", r#"{"title":"x","revision":"1","format":3}"#),
            ("../term_bank_1.json", "[]"),
        ],
    );
    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&traversal, &digest(&traversal)),
        Err(ImportError::UnsafeMemberName)
    ));

    let oversized = directory.path().join("oversized.zip");
    write_zip(
        &oversized,
        &[
            ("index.json", r#"{"title":"x","revision":"1","format":3}"#),
            ("term_bank_1.json", "[]"),
        ],
    );
    let limits = ImportLimits {
        max_member_bytes: 4,
        ..ImportLimits::for_tests()
    };
    assert!(matches!(
        YomitanImporter::new(limits).inspect(&oversized, &digest(&oversized)),
        Err(ImportError::MemberTooLarge)
    ));

    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&oversized, &"0".repeat(64)),
        Err(ImportError::ChecksumMismatch)
    ));
}

#[test]
fn duplicate_index_symlink_and_truncation_are_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let duplicate = directory.path().join("duplicate.zip");
    write_zip(
        &duplicate,
        &[
            ("index.json", r#"{"title":"x","revision":"1","format":3}"#),
            ("INDEX.JSON", r#"{"title":"y","revision":"2","format":3}"#),
            ("term_bank_1.json", "[]"),
        ],
    );
    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&duplicate, &digest(&duplicate)),
        Err(ImportError::DuplicateIndex)
    ));

    let symlink = directory.path().join("symlink.zip");
    let file = File::create(&symlink).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    writer.start_file("index.json", options).unwrap();
    writer
        .write_all(br#"{"title":"x","revision":"1","format":3}"#)
        .unwrap();
    writer
        .add_symlink("term_bank_1.json", "target", options)
        .unwrap();
    writer.finish().unwrap();
    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&symlink, &digest(&symlink)),
        Err(ImportError::UnsupportedMemberType)
    ));

    let truncated = directory.path().join("truncated.zip");
    write_zip(
        &truncated,
        &[
            ("index.json", r#"{"title":"x","revision":"1","format":3}"#),
            ("term_bank_1.json", "[]"),
        ],
    );
    let length = truncated.metadata().unwrap().len();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&truncated)
        .unwrap()
        .set_len(length - 12)
        .unwrap();
    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&truncated, &digest(&truncated)),
        Err(ImportError::InvalidArchive)
    ));
}

#[test]
fn encrypted_member_flag_is_rejected_without_requesting_a_password() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("encrypted.zip");
    write_zip(
        &path,
        &[
            ("index.json", r#"{"title":"x","revision":"1","format":3}"#),
            ("term_bank_1.json", "[]"),
        ],
    );
    let mut bytes = std::fs::read(&path).unwrap();
    let local = bytes
        .windows(4)
        .position(|window| window == [0x50, 0x4b, 0x03, 0x04])
        .unwrap();
    bytes[local + 6] |= 1;
    let central = bytes
        .windows(4)
        .position(|window| window == [0x50, 0x4b, 0x01, 0x02])
        .unwrap();
    bytes[central + 8] |= 1;
    std::fs::write(&path, bytes).unwrap();

    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&path, &digest(&path)),
        Err(ImportError::UnsupportedMemberType)
    ));
}

#[test]
fn unsupported_gloss_and_json_limits_fail_without_returning_content() {
    let directory = tempfile::tempdir().unwrap();
    let structured = directory.path().join("structured.zip");
    write_zip(
        &structured,
        &[
            ("index.json", r#"{"title":"x","revision":"1","format":3}"#),
            (
                "term_bank_1.json",
                r#"[["猫","ねこ",null,"",0,[{"type":"structured-content","content":{"tag":"script","content":"run"}}],1,""]]"#,
            ),
        ],
    );
    assert!(matches!(
        YomitanImporter::new(ImportLimits::default()).inspect(&structured, &digest(&structured)),
        Err(ImportError::InvalidTerm)
    ));

    let long_string = directory.path().join("long-string.zip");
    write_zip(
        &long_string,
        &[
            (
                "index.json",
                r#"{"title":"too long","revision":"1","format":3}"#,
            ),
            ("term_bank_1.json", "[]"),
        ],
    );
    let limits = ImportLimits {
        max_string_bytes: 4,
        ..ImportLimits::for_tests()
    };
    assert!(matches!(
        YomitanImporter::new(limits).inspect(&long_string, &digest(&long_string)),
        Err(ImportError::InvalidJson)
    ));

    let too_many = directory.path().join("too-many.zip");
    write_zip(
        &too_many,
        &[
            ("index.json", r#"{"title":"x","revision":"1","format":3}"#),
            (
                "term_bank_1.json",
                r#"[["猫","ねこ",null,"",0,["猫"],1,""],["犬","いぬ",null,"",0,["犬"],2,""]]"#,
            ),
        ],
    );
    let limits = ImportLimits {
        max_term_rows: 1,
        ..ImportLimits::for_tests()
    };
    assert!(matches!(
        YomitanImporter::new(limits).inspect(&too_many, &digest(&too_many)),
        Err(ImportError::TooManyTerms)
    ));
}
