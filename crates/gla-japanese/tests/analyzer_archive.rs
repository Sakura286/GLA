use std::fs;
use std::io::Write;

use gla_japanese::{AnalyzerArchiveError, AnalyzerArchiveImporter, AnalyzerArchiveLimits};
use lzma_rust2::{XzOptions, XzWriter};
use sha2::{Digest, Sha256};
use tar::{Builder, EntryType, Header};
use tempfile::tempdir;

fn append_file(builder: &mut Builder<Vec<u8>>, path: &str, bytes: &[u8]) {
    let mut header = Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    builder.append_data(&mut header, path, bytes).unwrap();
}

fn archive(extra: Option<(&str, EntryType)>) -> Vec<u8> {
    let mut builder = Builder::new(Vec::new());
    append_file(&mut builder, "ipadic-mecab-2_7_0/COPYING", b"license");
    append_file(&mut builder, "ipadic-mecab-2_7_0/NOTICE", b"notice");
    append_file(
        &mut builder,
        "ipadic-mecab-2_7_0/system.dic.zst",
        b"synthetic-dictionary",
    );
    if let Some((path, entry_type)) = extra {
        let mut header = Header::new_gnu();
        header.set_entry_type(entry_type);
        header.set_size(0);
        header.set_mode(0o777);
        if entry_type.is_symlink() {
            header.set_link_name("../../escape").unwrap();
        }
        header.set_cksum();
        builder.append_data(&mut header, path, &[][..]).unwrap();
    }
    builder.finish().unwrap();
    let tar = builder.into_inner().unwrap();
    let mut writer = XzWriter::new(Vec::new(), XzOptions::with_preset(1)).unwrap();
    writer.write_all(&tar).unwrap();
    writer.finish().unwrap()
}

fn checksum(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn exact_archive_extracts_only_dictionary_and_required_legal_material() {
    let directory = tempdir().unwrap();
    let bytes = archive(None);
    let path = directory.path().join("resource.tar.xz");
    fs::write(&path, &bytes).unwrap();

    let imported = AnalyzerArchiveImporter::new(AnalyzerArchiveLimits::for_tests())
        .inspect(&path, &checksum(&bytes), &checksum(b"synthetic-dictionary"))
        .unwrap();

    assert_eq!(imported.dictionary(), b"synthetic-dictionary");
    assert_eq!(imported.copying(), b"license");
    assert_eq!(imported.notice(), b"notice");
}

#[test]
fn rejects_links_extra_members_checksum_mismatch_and_expansion_overflow() {
    for extra in [
        Some(("ipadic-mecab-2_7_0/link", EntryType::Symlink)),
        Some(("ipadic-mecab-2_7_0/extra", EntryType::Regular)),
    ] {
        let directory = tempdir().unwrap();
        let bytes = archive(extra);
        let path = directory.path().join("resource.tar.xz");
        fs::write(&path, &bytes).unwrap();
        let error = AnalyzerArchiveImporter::new(AnalyzerArchiveLimits::for_tests())
            .inspect(&path, &checksum(&bytes), &checksum(b"synthetic-dictionary"))
            .unwrap_err();
        assert!(matches!(error, AnalyzerArchiveError::UnsafeArchive));
    }

    let directory = tempdir().unwrap();
    let bytes = archive(None);
    let path = directory.path().join("resource.tar.xz");
    fs::write(&path, &bytes).unwrap();
    let error = AnalyzerArchiveImporter::new(AnalyzerArchiveLimits::for_tests())
        .inspect(&path, &"0".repeat(64), &checksum(b"synthetic-dictionary"))
        .unwrap_err();
    assert!(matches!(error, AnalyzerArchiveError::ChecksumMismatch));

    let limits = AnalyzerArchiveLimits {
        max_archive_bytes: 1024 * 1024,
        max_members: 8,
        max_member_bytes: 8,
        max_expanded_bytes: 16,
    };
    let error = AnalyzerArchiveImporter::new(limits)
        .inspect(&path, &checksum(&bytes), &checksum(b"synthetic-dictionary"))
        .unwrap_err();
    assert!(matches!(error, AnalyzerArchiveError::ExpandedTooLarge));
}

#[test]
#[ignore = "requires the manifest-pinned Vibrato IPADIC archive"]
fn real_archive_matches_dictionary_and_legal_manifest() {
    let path = std::env::var_os("GLA_ANALYZER_ARCHIVE").expect("set GLA_ANALYZER_ARCHIVE");
    let imported = AnalyzerArchiveImporter::new(AnalyzerArchiveLimits::default())
        .inspect(
            path,
            "4764f983b7c3a9e1cb6a5ee945e00558efd812980e0dad61224f63ee3b0475d9",
            "82a6da70bb4a17be70f20ff44f650f9ad1d2b0b4fcb2f39c17fc797f92d0ab75",
        )
        .unwrap();
    assert_eq!(imported.dictionary().len(), 8_045_952);
    assert!(!imported.copying().is_empty());
    assert!(!imported.notice().is_empty());
}
