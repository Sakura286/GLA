//! Export behavior tests for archive v1 (Phase 6 Gate 9).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use gla_application::{
    AppPaths, ArchiveLimits, ArchiveMemberKind, ExportError, export_archive, validate_archive,
};
use gla_domain::{MediaAsset, MediaAssetId, Timestamp};
use gla_storage_sqlite::{
    SqliteMediaRepository, begin_write_transaction, open_connection, run_migrations,
};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

struct Setup {
    _directory: tempfile::TempDir,
    paths: AppPaths,
    destination_dir: PathBuf,
}

fn setup() -> Setup {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let paths = AppPaths {
        config: root.join("config"),
        data: root.join("data"),
        state: root.join("state"),
        cache: root.join("cache"),
        runtime: Some(root.join("runtime")),
    };
    for dir in [&paths.config, &paths.data, &paths.state, &paths.cache] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let database_path = paths.data.join("gla.sqlite3");
    let mut connection = open_connection(&database_path).unwrap();
    run_migrations(&mut connection).unwrap();
    let destination_dir = root.join("exports");
    std::fs::create_dir_all(&destination_dir).unwrap();
    Setup {
        _directory: directory,
        paths,
        destination_dir,
    }
}

fn insert_media_asset(data_root: &Path, content: &[u8]) -> String {
    let hash = sha256_hex(content);
    let mut connection = open_connection(&data_root.join("gla.sqlite3")).unwrap();
    let asset = MediaAsset::new(
        MediaAssetId::new(),
        hash.clone(),
        format!("media/sha256/{hash}.png"),
        "image/png".to_owned(),
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteMediaRepository::create(&transaction, &asset).unwrap();
    transaction.commit().unwrap();
    hash
}

fn write_media_file(data_root: &Path, hash: &str, content: &[u8]) {
    let path = data_root.join("media/sha256").join(format!("{hash}.png"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn insert_resource(data_root: &Path, id: &str, origin: &str, version: &str) {
    let connection = open_connection(&data_root.join("gla.sqlite3")).unwrap();
    let created_at = Timestamp::now().to_storage_string();
    connection
        .execute(
            "INSERT INTO resource_packages(
                 id,kind,version,source_url,license_id,checksum,installed,created_at,state,origin
             ) VALUES (?1,'dictionary',?2,'https://example.invalid','MIT','sum',1,?3,'active',?4)",
            [id, version, created_at.as_str(), origin],
        )
        .unwrap();
}

fn generous_limits() -> ArchiveLimits {
    ArchiveLimits {
        max_members: 64,
        max_member_bytes: 8 * 1024 * 1024,
        max_total_expanded_bytes: 64 * 1024 * 1024,
    }
}

fn run_export(setup: &Setup, destination: &Path) -> gla_application::ExportReport {
    export_archive(
        &setup.paths,
        destination,
        Timestamp::now(),
        Some("0.1.0-test"),
        &generous_limits(),
        None,
    )
    .unwrap()
}

fn archive_members(destination: &Path) -> Vec<(String, Vec<u8>)> {
    let file = std::fs::File::open(destination).unwrap();
    let mut archive = ZipArchive::new(file).unwrap();
    let mut members = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        members.push((entry.name().to_owned(), bytes));
    }
    members
}

fn manifest_of(destination: &Path) -> gla_application::ArchiveManifest {
    let members = archive_members(destination);
    let (_, bytes) = members
        .iter()
        .find(|(name, _)| name == "manifest.json")
        .unwrap();
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn export_produces_a_valid_archive_with_the_full_allowlisted_inventory() {
    let setup = setup();
    let media_a = insert_media_asset(&setup.paths.data, b"crop-a");
    let media_b = insert_media_asset(&setup.paths.data, b"crop-b");
    write_media_file(&setup.paths.data, &media_a, b"crop-a");
    write_media_file(&setup.paths.data, &media_b, b"crop-b");
    std::fs::write(
        setup.paths.config.join("active-game-profile-v1.json"),
        b"{\"schema_version\":1}",
    )
    .unwrap();
    let personal_id = "123e4567-e89b-42d3-a456-426614174000";
    insert_resource(
        &setup.paths.data,
        personal_id,
        "user_imported_personal",
        "1",
    );
    insert_resource(
        &setup.paths.data,
        "223e4567-e89b-42d3-a456-426614174000",
        "built_in_rebuildable",
        "2",
    );
    let personal_dir = setup
        .paths
        .data
        .join("personal-dictionaries")
        .join(personal_id);
    std::fs::create_dir_all(&personal_dir).unwrap();
    std::fs::write(personal_dir.join("term_bank_1.json"), b"[]").unwrap();
    let destination = setup.destination_dir.join("backup.zip");

    let report = run_export(&setup, &destination);

    assert!(destination.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            destination.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let scratch = setup._directory.path().join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    let validated = validate_archive(&destination, &scratch, &generous_limits()).unwrap();
    let manifest = &validated.manifest;
    assert_eq!(manifest.archive_schema_version, 1);
    assert_eq!(manifest.database_schema_version, 5);
    assert_eq!(manifest.app_version.as_deref(), Some("0.1.0-test"));
    assert_eq!(
        manifest.members.len(),
        5,
        "database + config + two media + one personal dictionary member"
    );
    for member in &manifest.members {
        assert!(member.byte_length > 0);
        assert_eq!(member.sha256.len(), 64);
    }
    let kinds = manifest
        .members
        .iter()
        .map(|member| member.kind)
        .collect::<Vec<_>>();
    for expected in [
        ArchiveMemberKind::Database,
        ArchiveMemberKind::Config,
        ArchiveMemberKind::Media,
        ArchiveMemberKind::PersonalDictionary,
    ] {
        assert!(kinds.contains(&expected), "missing kind {expected:?}");
    }
    assert_eq!(report.member_count, 5);
    assert_eq!(report.media_included, 2);
    assert_eq!(report.media_missing, 0);
    assert_eq!(report.personal_dictionaries_included, 1);
    assert_eq!(manifest_of(&destination), *manifest);
    let excluded = &manifest.excluded_categories;
    for category in ["cache", "runtime", "keyring", "built_in_resources"] {
        assert!(excluded.contains(&category.to_owned()));
    }
}

#[test]
fn export_snapshots_a_consistent_database_point_in_time() {
    let setup = setup();
    let database_path = setup.paths.data.join("gla.sqlite3");
    let connection = open_connection(&database_path).unwrap();
    connection
        .execute(
            "INSERT INTO games VALUES ('11111111-1111-4111-8111-111111111111','before',NULL,?1)",
            [Timestamp::now().to_storage_string()],
        )
        .unwrap();
    drop(connection);
    let destination = setup.destination_dir.join("snapshot.zip");

    run_export(&setup, &destination);

    let connection = open_connection(&database_path).unwrap();
    connection
        .execute(
            "INSERT INTO games VALUES ('22222222-2222-4222-8222-222222222222','after',NULL,?1)",
            [Timestamp::now().to_storage_string()],
        )
        .unwrap();
    drop(connection);

    let members = archive_members(&destination);
    let (_, database_bytes) = members
        .iter()
        .find(|(name, _)| name == "database/gla.sqlite3")
        .unwrap();
    let restored = setup._directory.path().join("restored.sqlite3");
    std::fs::write(&restored, database_bytes).unwrap();
    let connection = open_connection(&restored).unwrap();
    let titles: Vec<String> = connection
        .prepare("SELECT title FROM games ORDER BY title")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(titles, vec!["before".to_owned()]);
}

#[test]
fn export_skips_and_counts_media_files_missing_from_disk() {
    let setup = setup();
    let present = insert_media_asset(&setup.paths.data, b"present");
    insert_media_asset(&setup.paths.data, b"missing");
    write_media_file(&setup.paths.data, &present, b"present");
    let destination = setup.destination_dir.join("missing-media.zip");

    let report = run_export(&setup, &destination);

    assert_eq!(report.media_included, 1);
    assert_eq!(report.media_missing, 1);
    let manifest = manifest_of(&destination);
    assert_eq!(
        manifest
            .members
            .iter()
            .filter(|member| member.kind == ArchiveMemberKind::Media)
            .count(),
        1
    );
}

#[cfg(unix)]
#[test]
fn export_rejects_a_symlinked_inventory_file() {
    use std::os::unix::fs::symlink;

    let setup = setup();
    let hash = insert_media_asset(&setup.paths.data, b"linked");
    let outside = setup._directory.path().join("outside.png");
    std::fs::write(&outside, b"linked").unwrap();
    let media_dir = setup.paths.data.join("media/sha256");
    std::fs::create_dir_all(&media_dir).unwrap();
    symlink(&outside, media_dir.join(format!("{hash}.png"))).unwrap();
    let destination = setup.destination_dir.join("symlink.zip");

    let outcome = export_archive(
        &setup.paths,
        &destination,
        Timestamp::now(),
        None,
        &generous_limits(),
        None,
    );

    assert!(matches!(outcome, Err(ExportError::NotRegularFile)));
    assert!(!destination.exists());
}

#[test]
fn export_rejects_media_whose_content_does_not_match_its_hash() {
    let setup = setup();
    let hash = insert_media_asset(&setup.paths.data, b"original");
    write_media_file(&setup.paths.data, &hash, b"tampered");
    let destination = setup.destination_dir.join("tampered.zip");

    let outcome = export_archive(
        &setup.paths,
        &destination,
        Timestamp::now(),
        None,
        &generous_limits(),
        None,
    );

    assert!(matches!(
        outcome,
        Err(ExportError::Archive(
            gla_application::ArchiveError::MediaHashMismatch
        ))
    ));
    assert!(!destination.exists());
}

#[test]
fn export_never_overwrites_an_existing_destination() {
    let setup = setup();
    let destination = setup.destination_dir.join("existing.zip");
    std::fs::write(&destination, b"keep me").unwrap();

    let outcome = export_archive(
        &setup.paths,
        &destination,
        Timestamp::now(),
        None,
        &generous_limits(),
        None,
    );

    assert!(matches!(outcome, Err(ExportError::DestinationExists)));
    assert_eq!(std::fs::read(&destination).unwrap(), b"keep me");
}

#[test]
fn a_cancelled_export_leaves_no_destination_or_staging_behind() {
    let setup = setup();
    let cancel = AtomicBool::new(true);
    let destination = setup.destination_dir.join("cancelled.zip");

    let outcome = export_archive(
        &setup.paths,
        &destination,
        Timestamp::now(),
        None,
        &generous_limits(),
        Some(&cancel),
    );

    assert!(matches!(outcome, Err(ExportError::Cancelled)));
    assert!(!destination.exists());
    let leftovers = std::fs::read_dir(&setup.paths.state).unwrap().count();
    assert_eq!(leftovers, 0, "staging directories are always cleaned up");
    cancel.store(false, Ordering::Relaxed);
    run_export(&setup, &destination);
    assert!(destination.exists());
}

#[test]
fn excluded_roots_never_leak_secret_bytes_into_the_archive() {
    let setup = setup();
    let secret = b"SECRET-API-KEY-0123456789";
    std::fs::write(setup.paths.cache.join("ocr-model.cache"), secret).unwrap();
    std::fs::create_dir_all(setup.paths.state.join("backups")).unwrap();
    std::fs::write(
        setup.paths.state.join("backups/gla-backup-x.sqlite3"),
        secret,
    )
    .unwrap();
    std::fs::create_dir_all(setup.paths.runtime.as_ref().unwrap()).unwrap();
    std::fs::write(setup.paths.runtime.as_ref().unwrap().join("pipe"), secret).unwrap();
    let hash = insert_media_asset(&setup.paths.data, b"crop");
    write_media_file(&setup.paths.data, &hash, b"crop");
    let destination = setup.destination_dir.join("secrets.zip");

    run_export(&setup, &destination);

    let raw = std::fs::read(&destination).unwrap();
    assert!(
        !raw.windows(secret.len())
            .any(|window| window == secret.as_slice()),
        "no secret bytes anywhere in the archive container"
    );
    for (name, content) in archive_members(&destination) {
        assert!(
            !content
                .windows(secret.len())
                .any(|window| window == secret.as_slice()),
            "member {name} must not contain secret bytes"
        );
        assert!(!name.starts_with("backups/") && !name.starts_with("cache/"));
    }
}

#[test]
fn export_enforces_the_injected_archive_limits() {
    let setup = setup();
    let big = vec![7_u8; 2048];
    let hash = insert_media_asset(&setup.paths.data, &big);
    write_media_file(&setup.paths.data, &hash, &big);
    let small = ArchiveLimits {
        max_members: 64,
        max_member_bytes: 1024,
        max_total_expanded_bytes: 64 * 1024 * 1024,
    };
    let destination = setup.destination_dir.join("limited.zip");

    let outcome = export_archive(
        &setup.paths,
        &destination,
        Timestamp::now(),
        None,
        &small,
        None,
    );
    assert!(matches!(
        outcome,
        Err(ExportError::Archive(
            gla_application::ArchiveError::MemberTooLarge
        ))
    ));

    let tiny_count = ArchiveLimits {
        max_members: 2,
        max_member_bytes: 8 * 1024 * 1024,
        max_total_expanded_bytes: 64 * 1024 * 1024,
    };
    let outcome = export_archive(
        &setup.paths,
        &destination,
        Timestamp::now(),
        None,
        &tiny_count,
        None,
    );
    assert!(matches!(
        outcome,
        Err(ExportError::Archive(
            gla_application::ArchiveError::TooManyMembers
        ))
    ));
    assert!(!destination.exists());
}
