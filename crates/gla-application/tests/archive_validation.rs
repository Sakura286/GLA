//! Drives every case frozen in `fixtures/phase6/archive-cases-v1.json`
//! against `validate_archive`.

use std::io::{Cursor, Write};
use std::path::Path;

use gla_application::{
    ARCHIVE_SCHEMA_VERSION, ArchiveError, ArchiveLimits, ArchiveManifest, ArchiveMember,
    ArchiveMemberKind, EXCLUDED_CATEGORIES, INCLUDED_CATEGORIES, validate_archive,
};
use gla_storage_sqlite::{open_connection, run_migrations};
use sha2::{Digest, Sha256};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../fixtures/phase6/archive-cases-v1.json"
    ))
    .unwrap()
}

fn limits() -> ArchiveLimits {
    let limits = &fixture()["limits"];
    ArchiveLimits {
        max_members: limits["max_members"].as_u64().unwrap() as usize,
        max_member_bytes: limits["max_member_bytes"].as_u64().unwrap(),
        max_total_expanded_bytes: limits["max_total_expanded_bytes"].as_u64().unwrap(),
    }
}

/// Limits large enough for a real SQLite member. The frozen fixture limits
/// are intentionally tiny to exercise the size/count boundary cases, so the
/// other cases run with these instead.
fn generous_limits() -> ArchiveLimits {
    ArchiveLimits {
        max_members: 64,
        max_member_bytes: 8 * 1024 * 1024,
        max_total_expanded_bytes: 64 * 1024 * 1024,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn error_name(error: &ArchiveError) -> &'static str {
    match error {
        ArchiveError::UnsafePath => "unsafe_path",
        ArchiveError::DuplicatePath => "duplicate_path",
        ArchiveError::AmbiguousPath => "ambiguous_path",
        ArchiveError::NonRegularMember => "non_regular_member",
        ArchiveError::MemberTooLarge => "member_too_large",
        ArchiveError::TooManyMembers => "too_many_members",
        ArchiveError::ArchiveTooLarge => "archive_too_large",
        ArchiveError::TruncatedArchive => "truncated_archive",
        ArchiveError::InvalidManifest => "invalid_manifest",
        ArchiveError::UnlistedMember => "unlisted_member",
        ArchiveError::MissingMember => "missing_member",
        ArchiveError::ChecksumMismatch => "checksum_mismatch",
        ArchiveError::EncryptedMember => "encrypted_member",
        ArchiveError::UnsupportedCompression => "unsupported_compression",
        ArchiveError::UnsupportedArchiveVersion { .. } => "unsupported_archive_version",
        ArchiveError::UnsupportedDatabaseVersion { .. } => "unsupported_database_version",
        ArchiveError::MediaHashMismatch => "media_hash_mismatch",
        ArchiveError::InvalidDatabase(_) => "invalid_database",
        ArchiveError::Io(_) => "io",
    }
}

fn manifest_bytes(member_specs: &[(String, ArchiveMemberKind, Vec<u8>)]) -> Vec<u8> {
    let manifest = ArchiveManifest {
        archive_schema_version: ARCHIVE_SCHEMA_VERSION,
        database_schema_version: 5,
        created_at: "2026-07-17T00:00:00.000Z".to_owned(),
        app_version: None,
        included_categories: INCLUDED_CATEGORIES.map(str::to_owned).to_vec(),
        excluded_categories: EXCLUDED_CATEGORIES.map(str::to_owned).to_vec(),
        members: member_specs
            .iter()
            .map(|(path, kind, content)| ArchiveMember {
                path: path.clone(),
                kind: *kind,
                byte_length: content.len() as u64,
                sha256: sha256_hex(content),
            })
            .collect(),
    };
    manifest.canonical_json().unwrap()
}

fn add_file(writer: &mut ZipWriter<Cursor<Vec<u8>>>, name: &str, content: &[u8]) {
    writer
        .start_file(name, SimpleFileOptions::default())
        .unwrap();
    writer.write_all(content).unwrap();
}

fn finish(writer: ZipWriter<Cursor<Vec<u8>>>) -> Vec<u8> {
    writer.finish().unwrap().into_inner()
}

/// A database member that passes integrity and version checks.
fn valid_database_bytes(directory: &Path) -> Vec<u8> {
    let database_path = directory.join("member-database.sqlite3");
    let mut connection = open_connection(&database_path).unwrap();
    run_migrations(&mut connection).unwrap();
    drop(connection);
    std::fs::read(&database_path).unwrap()
}

fn write_archive(directory: &Path, bytes: &[u8]) -> std::path::PathBuf {
    let path = directory.join("case.zip");
    std::fs::write(&path, bytes).unwrap();
    path
}

fn validate(directory: &Path, bytes: &[u8]) -> Result<(), ArchiveError> {
    validate_with(directory, bytes, &generous_limits())
}

fn validate_with(
    directory: &Path,
    bytes: &[u8],
    limits: &ArchiveLimits,
) -> Result<(), ArchiveError> {
    let archive = write_archive(directory, bytes);
    let scratch = directory.join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    validate_archive(&archive, &scratch, limits).map(|_| ())
}

fn build_case_zip(
    _directory: &Path,
    member_specs: &[(String, ArchiveMemberKind, Vec<u8>)],
    manifest_override: Option<Vec<u8>>,
) -> Vec<u8> {
    let manifest = manifest_override.unwrap_or_else(|| manifest_bytes(member_specs));
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    add_file(&mut writer, "manifest.json", &manifest);
    for (path, _, content) in member_specs {
        add_file(&mut writer, path, content);
    }
    finish(writer)
}

#[test]
fn valid_minimal_archive_is_accepted() {
    let directory = tempfile::tempdir().unwrap();
    let database = valid_database_bytes(directory.path());
    let specs = vec![(
        "database/gla.sqlite3".to_owned(),
        ArchiveMemberKind::Database,
        database,
    )];
    let bytes = build_case_zip(directory.path(), &specs, None);
    assert_eq!(
        fixture()["valid_minimal"]["expected"].as_str().unwrap(),
        "accepted"
    );
    validate(directory.path(), &bytes).unwrap();
}

#[test]
fn every_frozen_hostile_case_is_rejected_with_its_expected_error() {
    let cases = fixture()["hostile_cases"].as_array().unwrap().clone();
    assert_eq!(cases.len(), 16, "all frozen hostile cases must run");
    for case in cases {
        let id = case["id"].as_str().unwrap().to_owned();
        let expected = case["expected_error"].as_str().unwrap().to_owned();
        let directory = tempfile::tempdir().unwrap();
        let database = || valid_database_bytes(directory.path());
        let bytes = match id.as_str() {
            "parent-traversal" => {
                let specs = vec![(
                    "../escape".to_owned(),
                    ArchiveMemberKind::Media,
                    b"x".to_vec(),
                )];
                build_case_zip(directory.path(), &specs, None)
            }
            "absolute-path" => {
                let specs = vec![(
                    "/tmp/escape".to_owned(),
                    ArchiveMemberKind::Media,
                    b"x".to_vec(),
                )];
                build_case_zip(directory.path(), &specs, None)
            }
            "backslash-ambiguity" => {
                let specs = vec![(
                    "media\\asset.png".to_owned(),
                    ArchiveMemberKind::Media,
                    b"x".to_vec(),
                )];
                build_case_zip(directory.path(), &specs, None)
            }
            "duplicate-name" => {
                // ZipWriter refuses duplicate names, so write a same-length
                // placeholder and patch both header occurrences afterwards.
                let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
                let manifest = manifest_bytes(&[]);
                add_file(&mut writer, "manifest.json", &manifest);
                add_file(&mut writer, "xanifest.json", &manifest);
                let mut bytes = finish(writer);
                replace_all(&mut bytes, b"xanifest.json", b"manifest.json");
                bytes
            }
            "unicode-collision" => {
                let specs = vec![
                    (
                        "config/caf\u{e9}.json".to_owned(),
                        ArchiveMemberKind::Config,
                        b"a".to_vec(),
                    ),
                    (
                        "config/cafe\u{301}.json".to_owned(),
                        ArchiveMemberKind::Config,
                        b"b".to_vec(),
                    ),
                ];
                build_case_zip(directory.path(), &specs, None)
            }
            "case-collision" => {
                let specs = vec![
                    (
                        "media/A.png".to_owned(),
                        ArchiveMemberKind::Media,
                        b"a".to_vec(),
                    ),
                    (
                        "media/a.png".to_owned(),
                        ArchiveMemberKind::Media,
                        b"b".to_vec(),
                    ),
                ];
                build_case_zip(directory.path(), &specs, None)
            }
            "symlink" => {
                let hash = "a".repeat(64);
                let name = format!("media/sha256/{hash}.png");
                let manifest =
                    manifest_bytes(&[(name.clone(), ArchiveMemberKind::Media, b"target".to_vec())]);
                let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
                add_file(&mut writer, "manifest.json", &manifest);
                writer
                    .add_symlink(&name, "/etc/passwd", SimpleFileOptions::default())
                    .unwrap();
                finish(writer)
            }
            "directory-entry" => {
                let manifest = manifest_bytes(&[]);
                let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
                add_file(&mut writer, "manifest.json", &manifest);
                writer
                    .add_directory("media", SimpleFileOptions::default())
                    .unwrap();
                finish(writer)
            }
            "oversized-member" => {
                let declared = case["declared_bytes"].as_u64().unwrap() as usize;
                let specs = vec![(
                    "database/gla.sqlite3".to_owned(),
                    ArchiveMemberKind::Database,
                    vec![0_u8; declared],
                )];
                build_case_zip(directory.path(), &specs, None)
            }
            "excessive-count" => {
                let count = case["member_count"].as_u64().unwrap() as usize;
                let mut specs = Vec::new();
                for index in 0..count - 1 {
                    specs.push((
                        format!("media/sha256/{:064x}", index + 1),
                        ArchiveMemberKind::Media,
                        b"x".to_vec(),
                    ));
                }
                build_case_zip(directory.path(), &specs, None)
            }
            "total-expanded-limit" => {
                let sizes = case["member_sizes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|size| size.as_u64().unwrap() as usize)
                    .collect::<Vec<_>>();
                let specs = sizes
                    .iter()
                    .enumerate()
                    .map(|(index, size)| {
                        (
                            format!("media/sha256/{:064x}", index + 1),
                            ArchiveMemberKind::Media,
                            vec![7_u8; *size],
                        )
                    })
                    .collect::<Vec<_>>();
                build_case_zip(directory.path(), &specs, None)
            }
            "truncated-data" => {
                let specs = vec![(
                    "database/gla.sqlite3".to_owned(),
                    ArchiveMemberKind::Database,
                    database(),
                )];
                let mut bytes = build_case_zip(directory.path(), &specs, None);
                let chop = case["truncate_last_bytes"].as_u64().unwrap() as usize;
                bytes.truncate(bytes.len() - chop);
                bytes
            }
            "malformed-manifest" => {
                let specs = vec![(
                    "database/gla.sqlite3".to_owned(),
                    ArchiveMemberKind::Database,
                    database(),
                )];
                build_case_zip(
                    directory.path(),
                    &specs,
                    Some(case["manifest"].as_str().unwrap().as_bytes().to_vec()),
                )
            }
            "unlisted-member" => {
                let database = database();
                let manifest = manifest_bytes(&[(
                    "database/gla.sqlite3".to_owned(),
                    ArchiveMemberKind::Database,
                    database.clone(),
                )]);
                let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
                add_file(&mut writer, "manifest.json", &manifest);
                add_file(&mut writer, "database/gla.sqlite3", &database);
                add_file(&mut writer, "extra.bin", b"unlisted");
                finish(writer)
            }
            "checksum-mismatch" => {
                let specs = vec![(
                    "database/gla.sqlite3".to_owned(),
                    ArchiveMemberKind::Database,
                    database(),
                )];
                let manifest = manifest_bytes(&specs);
                let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
                add_file(&mut writer, "manifest.json", &manifest);
                let mut mutated = specs[0].2.clone();
                mutated[0] ^= 0xff;
                add_file(&mut writer, "database/gla.sqlite3", &mutated);
                finish(writer)
            }
            "encrypted-entry" => {
                let specs = vec![(
                    "database/gla.sqlite3".to_owned(),
                    ArchiveMemberKind::Database,
                    database(),
                )];
                let mut bytes = build_case_zip(directory.path(), &specs, None);
                mark_first_data_member_encrypted(&mut bytes);
                bytes
            }
            other => panic!("unhandled frozen hostile case: {other}"),
        };
        let case_limits = match id.as_str() {
            "oversized-member" | "excessive-count" | "total-expanded-limit" => limits(),
            _ => generous_limits(),
        };
        let outcome = validate_with(directory.path(), &bytes, &case_limits);
        assert!(
            outcome.is_err(),
            "case {id} must be rejected, but validation passed"
        );
        let error = outcome.unwrap_err();
        assert_eq!(
            error_name(&error),
            expected,
            "case {id} produced {error}, expected {expected}"
        );
    }
}

fn replace_all(bytes: &mut [u8], from: &[u8], to: &[u8]) {
    assert_eq!(from.len(), to.len());
    let mut index = 0;
    while index + from.len() <= bytes.len() {
        if bytes[index..index + from.len()] == *from {
            bytes[index..index + to.len()].copy_from_slice(to);
            index += to.len();
        } else {
            index += 1;
        }
    }
}

/// Sets the encryption flag on the first non-manifest member, in both the
/// local header and the central directory, without encrypting anything.
fn mark_first_data_member_encrypted(bytes: &mut [u8]) {
    let local = bytes
        .windows(4)
        .position(|window| window == b"PK\x03\x04")
        .unwrap();
    let mut cursor = local;
    loop {
        let name_length = u16::from_le_bytes([bytes[cursor + 26], bytes[cursor + 27]]) as usize;
        let extra_length = u16::from_le_bytes([bytes[cursor + 28], bytes[cursor + 29]]) as usize;
        let name_start = cursor + 30;
        let name = std::str::from_utf8(&bytes[name_start..name_start + name_length])
            .unwrap()
            .to_owned();
        if name != "manifest.json" {
            bytes[cursor + 6] |= 0x01;
            break;
        }
        let compressed = u32::from_le_bytes([
            bytes[cursor + 18],
            bytes[cursor + 19],
            bytes[cursor + 20],
            bytes[cursor + 21],
        ]) as usize;
        cursor = name_start + name_length + extra_length + compressed;
        if bytes[cursor..].windows(4).next() != Some(b"PK\x03\x04") {
            panic!("expected another local header");
        }
    }
    let mut central = None;
    for index in 0..bytes.len().saturating_sub(4) {
        if bytes[index..].windows(4).next() == Some(b"PK\x01\x02") {
            let name_length = u16::from_le_bytes([bytes[index + 28], bytes[index + 29]]) as usize;
            let name_start = index + 46;
            if &bytes[name_start..name_start + name_length] != b"manifest.json" {
                central = Some(index);
                break;
            }
        }
    }
    let central = central.expect("a central-directory record for the data member");
    bytes[central + 8] |= 0x01;
}

#[test]
fn manifest_listing_a_missing_member_is_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let database = valid_database_bytes(directory.path());
    let mut specs = vec![(
        "database/gla.sqlite3".to_owned(),
        ArchiveMemberKind::Database,
        database,
    )];
    let manifest = manifest_bytes(&specs);
    // List a media member that the archive does not contain.
    specs.push((
        format!("media/sha256/{}.png", "b".repeat(64)),
        ArchiveMemberKind::Media,
        b"missing".to_vec(),
    ));
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    add_file(&mut writer, "manifest.json", &manifest_bytes(&specs));
    add_file(&mut writer, "database/gla.sqlite3", &specs[0].2.clone());
    let bytes = finish(writer);
    let _ = manifest;

    let outcome = validate(directory.path(), &bytes);
    assert!(matches!(outcome, Err(ArchiveError::MissingMember)));
}

#[test]
fn media_content_must_match_its_content_addressed_path() {
    let directory = tempfile::tempdir().unwrap();
    let content = b"not matching the name hash".to_vec();
    let wrong_name = format!("media/sha256/{}.png", "c".repeat(64));
    let specs = vec![
        (
            "database/gla.sqlite3".to_owned(),
            ArchiveMemberKind::Database,
            valid_database_bytes(directory.path()),
        ),
        (wrong_name, ArchiveMemberKind::Media, content),
    ];
    let bytes = build_case_zip(directory.path(), &specs, None);

    let outcome = validate(directory.path(), &bytes);
    assert!(matches!(outcome, Err(ArchiveError::MediaHashMismatch)));
}

#[test]
fn a_corrupt_or_future_database_member_is_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let corrupt = vec![0_u8; 128];
    let specs = vec![(
        "database/gla.sqlite3".to_owned(),
        ArchiveMemberKind::Database,
        corrupt,
    )];
    let bytes = build_case_zip(directory.path(), &specs, None);
    assert!(matches!(
        validate(directory.path(), &bytes),
        Err(ArchiveError::InvalidDatabase(_))
    ));

    let directory = tempfile::tempdir().unwrap();
    let database_path = directory.path().join("future.sqlite3");
    let mut connection = open_connection(&database_path).unwrap();
    run_migrations(&mut connection).unwrap();
    connection
        .execute(
            "INSERT INTO schema_migrations(version, description, applied_at)
             VALUES (99, 'future', '2026-07-17T00:00:00.000Z')",
            [],
        )
        .unwrap();
    drop(connection);
    let specs = vec![(
        "database/gla.sqlite3".to_owned(),
        ArchiveMemberKind::Database,
        std::fs::read(&database_path).unwrap(),
    )];
    let bytes = build_case_zip(directory.path(), &specs, None);
    assert!(matches!(
        validate(directory.path(), &bytes),
        Err(ArchiveError::UnsupportedDatabaseVersion {
            found: 99,
            supported: 5
        })
    ));
}

#[test]
fn a_future_archive_schema_version_is_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let database = valid_database_bytes(directory.path());
    let specs = vec![(
        "database/gla.sqlite3".to_owned(),
        ArchiveMemberKind::Database,
        database,
    )];
    let mut manifest: serde_json::Value = serde_json::from_slice(&manifest_bytes(&specs)).unwrap();
    manifest["archive_schema_version"] = serde_json::json!(2);
    let bytes = build_case_zip(
        directory.path(),
        &specs,
        Some(serde_json::to_vec(&manifest).unwrap()),
    );
    assert!(matches!(
        validate(directory.path(), &bytes),
        Err(ArchiveError::UnsupportedArchiveVersion {
            found: 2,
            supported: 1
        })
    ));
}
