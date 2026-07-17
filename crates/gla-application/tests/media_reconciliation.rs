use std::fs;
use std::path::{Path, PathBuf};

use gla_application::{MediaReconciliationReport, reconcile_orphan_media};
use gla_domain::{MediaAsset, MediaAssetId, Timestamp};
use gla_storage_sqlite::{
    SqliteMediaRepository, begin_write_transaction, open_connection, run_migrations,
};
use sha2::{Digest, Sha256};

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

struct Setup {
    _directory: tempfile::TempDir,
    data_root: PathBuf,
    database_path: PathBuf,
}

fn setup() -> Setup {
    let directory = tempfile::tempdir().unwrap();
    let data_root = directory.path().join("data");
    fs::create_dir_all(&data_root).unwrap();
    let database_path = data_root.join("gla.sqlite3");
    let mut connection = open_connection(&database_path).unwrap();
    run_migrations(&mut connection).unwrap();
    Setup {
        _directory: directory,
        data_root,
        database_path,
    }
}

fn insert_media_asset(database_path: &Path, content_hash: &str) {
    let mut connection = open_connection(database_path).unwrap();
    let asset = MediaAsset::new(
        MediaAssetId::new(),
        content_hash.to_owned(),
        format!("media/sha256/{content_hash}.png"),
        "image/png".to_owned(),
        Timestamp::now(),
    )
    .unwrap();
    let transaction = begin_write_transaction(&mut connection).unwrap();
    SqliteMediaRepository::create(&transaction, &asset).unwrap();
    transaction.commit().unwrap();
}

fn write_media_file(data_root: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = data_root.join("media/sha256").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn orphan_media_files_are_removed_while_referenced_media_is_kept() {
    let setup = setup();
    let referenced_bytes = b"referenced-crop";
    let orphan_bytes = b"orphan-crop";
    let referenced_hash = sha256_hex(referenced_bytes);
    let orphan_hash = sha256_hex(orphan_bytes);
    insert_media_asset(&setup.database_path, &referenced_hash);
    let referenced = write_media_file(
        &setup.data_root,
        &format!("{referenced_hash}.png"),
        referenced_bytes,
    );
    let orphan = write_media_file(
        &setup.data_root,
        &format!("{orphan_hash}.png"),
        orphan_bytes,
    );

    let report = reconcile_orphan_media(&setup.data_root, &setup.database_path).unwrap();

    assert_eq!(
        report,
        MediaReconciliationReport {
            inspected: 2,
            removed_orphans: 1,
            removed_temporary: 0,
            remaining_candidates: false,
        }
    );
    assert!(referenced.exists(), "referenced media must survive");
    assert!(!orphan.exists(), "unreferenced media must be removed");
}

#[test]
fn stale_temporary_files_are_removed_while_foreign_entries_are_untouched() {
    let setup = setup();
    let temp_hash = sha256_hex(b"interrupted-promotion");
    let temporary = write_media_file(&setup.data_root, &format!(".{temp_hash}.tmp"), b"partial");
    let stray = write_media_file(&setup.data_root, "not-a-media-name.png", b"stray");
    let subdirectory = setup.data_root.join("media/sha256/nested");
    fs::create_dir_all(&subdirectory).unwrap();

    let report = reconcile_orphan_media(&setup.data_root, &setup.database_path).unwrap();

    assert_eq!(
        report,
        MediaReconciliationReport {
            inspected: 1,
            removed_orphans: 0,
            removed_temporary: 1,
            remaining_candidates: false,
        }
    );
    assert!(!temporary.exists(), "stale promotion temporary removed");
    assert!(stray.exists(), "unknown names are not ours to delete");
    assert!(subdirectory.exists(), "directories are never removed");
}

#[cfg(unix)]
#[test]
fn reconciliation_removes_unreferenced_symlinks_without_touching_their_targets() {
    use std::os::unix::fs::symlink;

    let setup = setup();
    let outside = setup.data_root.join("outside.txt");
    fs::write(&outside, b"target-content").unwrap();
    let link_hash = sha256_hex(b"link-name-only");
    let link = setup
        .data_root
        .join("media/sha256")
        .join(format!("{link_hash}.png"));
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    symlink(&outside, &link).unwrap();

    let report = reconcile_orphan_media(&setup.data_root, &setup.database_path).unwrap();

    assert_eq!(report.removed_orphans, 1);
    assert!(
        link.symlink_metadata().is_err(),
        "the unreferenced symlink itself is removed"
    );
    assert_eq!(
        fs::read(&outside).unwrap(),
        b"target-content",
        "the link target outside the media root is never followed or deleted"
    );
}

#[test]
fn missing_media_root_or_database_reconciles_to_an_empty_report() {
    let setup = setup();
    let orphan = write_media_file(
        &setup.data_root,
        &format!("{}.png", sha256_hex(b"orphan")),
        b"orphan",
    );

    let no_database = reconcile_orphan_media(
        &setup.data_root,
        &setup.data_root.join("no-such-database.sqlite3"),
    )
    .unwrap();
    assert_eq!(no_database, MediaReconciliationReport::default());
    assert!(
        orphan.exists(),
        "without a database there is no reference source, so nothing is deleted"
    );

    let empty_root = setup.data_root.join("empty-data");
    let report = reconcile_orphan_media(&empty_root, &setup.database_path).unwrap();
    assert_eq!(report, MediaReconciliationReport::default());
}

#[test]
fn reconciliation_is_bounded_and_reports_remaining_candidates() {
    let setup = setup();
    let total = gla_application::MEDIA_RECONCILIATION_MAXIMUM_ENTRIES + 3;
    for index in 0..total {
        let hash = sha256_hex(format!("orphan-{index}").as_bytes());
        write_media_file(&setup.data_root, &format!("{hash}.png"), b"orphan");
    }

    let first = reconcile_orphan_media(&setup.data_root, &setup.database_path).unwrap();
    assert_eq!(
        first.removed_orphans,
        gla_application::MEDIA_RECONCILIATION_MAXIMUM_ENTRIES
    );
    assert!(first.remaining_candidates);

    let second = reconcile_orphan_media(&setup.data_root, &setup.database_path).unwrap();
    assert_eq!(second.removed_orphans, 3);
    assert!(!second.remaining_candidates);
    assert_eq!(
        fs::read_dir(setup.data_root.join("media/sha256"))
            .unwrap()
            .count(),
        0
    );
}
