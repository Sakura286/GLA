use std::fs::File;
use std::io::Write;

use gla_dictionary::{
    DictionaryIndex, DictionaryIndexBuilder, DictionaryIndexSpec, DictionarySet, ImportLimits,
    LookupCandidate, MatchKind, SimplifiedChineseConverter, WiktionaryImporter, WiktionaryLimits,
    WiktionarySource, YomitanImporter,
};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

fn source(directory: &tempfile::TempDir) -> (std::path::PathBuf, String) {
    let path = directory.path().join("source.zip");
    let file = File::create(&path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    writer.start_file("index.json", options).unwrap();
    writer
        .write_all(r#"{"title":"Synthetic","revision":"1","format":3,"targetLanguage":"zh","attribution":"Project fixture"}"#.as_bytes())
        .unwrap();
    writer.start_file("term_bank_1.json", options).unwrap();
    writer
        .write_all(
            r#"[["食べる","たべる",null,"v1",5,["吃"],1,"common"],["食べる","くう",null,"v1",10,["食用"],2,"rare"],["たべる","",null,"",1,["平假名"],3,""]]"#.as_bytes(),
        )
        .unwrap();
    writer.finish().unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let digest: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    (path, digest)
}

#[test]
fn reading_agreement_ranks_before_upstream_score() {
    let directory = tempfile::tempdir().unwrap();
    let (source, checksum) = source(&directory);
    let dictionary = YomitanImporter::new(ImportLimits::for_tests())
        .inspect(&source, &checksum)
        .unwrap();
    let spec = DictionaryIndexSpec::new(
        "dict-synthetic".into(),
        "v1".into(),
        checksum,
        "transform-v1".into(),
    )
    .unwrap();
    let index_path = directory.path().join("reading.sqlite3");
    DictionaryIndexBuilder::build(&index_path, &spec, &dictionary).unwrap();
    let index = DictionaryIndex::open(index_path, &spec).unwrap();

    let results = index
        .lookup(
            &[LookupCandidate::with_preferred_reading(
                "食べる".into(),
                MatchKind::Lemma,
                Some("たべる".into()),
            )
            .unwrap()],
            10,
        )
        .unwrap();

    assert_eq!(results[0].score(), 5.0);
    assert!(results[0].reading_agreement());
    assert_eq!(results[1].score(), 10.0);
    assert!(!results[1].reading_agreement());
}

#[test]
fn immutable_index_round_trips_metadata_and_ranks_lookup_deterministically() {
    let directory = tempfile::tempdir().unwrap();
    let (source, checksum) = source(&directory);
    let dictionary = YomitanImporter::new(ImportLimits::for_tests())
        .inspect(&source, &checksum)
        .unwrap();
    let index_path = directory.path().join("index.sqlite3");
    let spec = DictionaryIndexSpec::new(
        "dict-synthetic".into(),
        "v1".into(),
        checksum,
        "transform-v1".into(),
    )
    .unwrap();

    DictionaryIndexBuilder::build(&index_path, &spec, &dictionary).unwrap();
    let index = DictionaryIndex::open(&index_path, &spec).unwrap();
    assert_eq!(index.title(), "Synthetic");
    assert_eq!(index.entry_count(), 3);

    let results = index
        .lookup(
            &[
                LookupCandidate::new("たべる".into(), MatchKind::Reading).unwrap(),
                LookupCandidate::new("食べる".into(), MatchKind::Lemma).unwrap(),
            ],
            10,
        )
        .unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].match_kind(), MatchKind::Lemma);
    assert_eq!(results[0].score(), 10.0);
    assert_eq!(results[0].senses().len(), 1);
    assert_eq!(results[0].senses()[0].ordinal(), 0);
    assert_eq!(results[0].senses()[0].original_gloss(), "食用");
    assert_eq!(results[0].senses()[0].displayed_gloss(), "食用");
    let resolved = index
        .resolve_sense(results[0].entry_key(), results[0].senses()[0].ordinal())
        .unwrap()
        .expect("exact lookup result should resolve its selected sense");
    assert_eq!(resolved.entry_key(), results[0].entry_key());
    assert_eq!(resolved.term(), "食べる");
    assert_eq!(resolved.reading(), Some("くう"));
    assert_eq!(resolved.sense(), &results[0].senses()[0]);
    assert!(
        index
            .resolve_sense(results[0].entry_key(), 999)
            .unwrap()
            .is_none()
    );
    assert_eq!(results[1].score(), 5.0);
    assert_eq!(results[2].match_kind(), MatchKind::Reading);

    assert!(DictionaryIndexBuilder::build(&index_path, &spec, &dictionary).is_err());
}

#[test]
fn opening_wrong_or_corrupt_version_requests_reinstall() {
    let directory = tempfile::tempdir().unwrap();
    let (source, checksum) = source(&directory);
    let dictionary = YomitanImporter::new(ImportLimits::for_tests())
        .inspect(&source, &checksum)
        .unwrap();
    let index_path = directory.path().join("index.sqlite3");
    let spec = DictionaryIndexSpec::new(
        "dict-synthetic".into(),
        "v1".into(),
        checksum,
        "transform-v1".into(),
    )
    .unwrap();
    DictionaryIndexBuilder::build(&index_path, &spec, &dictionary).unwrap();

    let wrong = DictionaryIndexSpec::new(
        "dict-synthetic".into(),
        "v2".into(),
        "0".repeat(64),
        "transform-v1".into(),
    )
    .unwrap();
    assert!(DictionaryIndex::open(&index_path, &wrong).is_err());

    let mut permissions = std::fs::metadata(&index_path).unwrap().permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o600);
    }
    std::fs::set_permissions(&index_path, permissions).unwrap();
    std::fs::write(&index_path, b"corrupt").unwrap();
    assert!(DictionaryIndex::open(&index_path, &spec).is_err());
}

#[test]
fn wiktionary_index_preserves_original_gloss_and_entry_attribution() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("source.jsonl");
    let source = concat!(
        r#"{"word":"辭書","lang_code":"ja","lang":"日語","pos":"noun","senses":[{"id":"sense-1","glosses":["軟體詞典"]}],"forms":[{"form":"辞書","tags":["alternative"]}]}"#,
        "\n",
    );
    std::fs::write(&source_path, source).unwrap();
    let source_checksum: String = Sha256::digest(source.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let converter = SimplifiedChineseConverter::new().unwrap();
    let imported = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect(
            &[WiktionarySource::new(
                &source_path,
                &source_checksum,
                "日語",
            )],
            &converter,
        )
        .unwrap();
    let spec = DictionaryIndexSpec::new(
        "wiktionary".to_owned(),
        "2026-07-06".to_owned(),
        source_checksum,
        "1".repeat(64),
    )
    .unwrap();
    let index_path = directory.path().join("wiktionary.sqlite3");

    DictionaryIndexBuilder::build_normalized(&index_path, &spec, imported.dictionary()).unwrap();
    let index = DictionaryIndex::open(&index_path, &spec).unwrap();
    let results = index
        .lookup(
            &[LookupCandidate::new("辞書".to_owned(), MatchKind::Normalized).unwrap()],
            10,
        )
        .unwrap();

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].senses().len(), 1);
    assert_eq!(results[0].senses()[0].ordinal(), 0);
    assert_eq!(results[0].senses()[0].displayed_gloss(), "软体词典");
    assert_eq!(results[0].senses()[0].original_gloss(), "軟體詞典");
    assert_eq!(
        results[0].attribution_url(),
        Some("https://zh.wiktionary.org/wiki/%E8%BE%AD%E6%9B%B8")
    );
}

#[test]
fn cancelled_normalized_build_removes_the_partial_index() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("source.jsonl");
    let source = concat!(
        r#"{"word":"読む","lang_code":"ja","lang":"日語","pos":"verb","senses":[{"glosses":["閱讀"]}]}"#,
        "\n",
    );
    std::fs::write(&source_path, source).unwrap();
    let checksum: String = Sha256::digest(source.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let imported = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect(
            &[WiktionarySource::new(&source_path, &checksum, "日語")],
            &SimplifiedChineseConverter::new().unwrap(),
        )
        .unwrap();
    let spec = DictionaryIndexSpec::new(
        "wiktionary".into(),
        "v1".into(),
        checksum,
        "transform-v1".into(),
    )
    .unwrap();
    let index_path = directory.path().join("cancelled.sqlite3");

    let error = DictionaryIndexBuilder::build_normalized_cancellable(
        &index_path,
        &spec,
        imported.dictionary(),
        || true,
    )
    .unwrap_err();

    assert!(matches!(error, gla_dictionary::IndexError::Cancelled));
    assert!(!index_path.exists());
}

#[test]
fn dictionary_set_ranks_sources_deterministically_and_preserves_identity() {
    let directory = tempfile::tempdir().unwrap();
    let (source, checksum) = source(&directory);
    let dictionary = YomitanImporter::new(ImportLimits::for_tests())
        .inspect(&source, &checksum)
        .unwrap();
    let secondary_spec = DictionaryIndexSpec::new(
        "secondary".into(),
        "v1".into(),
        checksum.clone(),
        "transform-v1".into(),
    )
    .unwrap();
    let primary_spec = DictionaryIndexSpec::new(
        "primary".into(),
        "v1".into(),
        checksum,
        "transform-v1".into(),
    )
    .unwrap();
    let secondary_path = directory.path().join("secondary.sqlite3");
    let primary_path = directory.path().join("primary.sqlite3");
    DictionaryIndexBuilder::build(&secondary_path, &secondary_spec, &dictionary).unwrap();
    DictionaryIndexBuilder::build(&primary_path, &primary_spec, &dictionary).unwrap();
    let mut set = DictionarySet::new();
    set.add(
        secondary_spec.dictionary_id().to_owned(),
        20,
        DictionaryIndex::open(secondary_path, &secondary_spec).unwrap(),
    )
    .unwrap();
    set.add(
        primary_spec.dictionary_id().to_owned(),
        10,
        DictionaryIndex::open(primary_path, &primary_spec).unwrap(),
    )
    .unwrap();

    let results = set
        .lookup(
            &[LookupCandidate::new("食べる".into(), MatchKind::Lemma).unwrap()],
            20,
        )
        .unwrap();

    assert_eq!(results.len(), 4);
    assert_eq!(results[0].dictionary_id(), "primary");
    assert_eq!(results[1].dictionary_id(), "primary");
    assert_eq!(results[0].entry().score(), 10.0);
    assert_eq!(results[1].entry().score(), 5.0);
    assert_eq!(results[2].dictionary_id(), "secondary");
    assert_eq!(results[0].dictionary_title(), "Synthetic");
    assert_eq!(results[0].active_version(), "v1");
    assert_eq!(results[0].target_language(), "zh");
}
