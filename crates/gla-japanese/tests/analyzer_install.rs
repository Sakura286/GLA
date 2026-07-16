use std::fs;
use std::io::Write;

use gla_japanese::{
    AnalyzerArchiveImporter, AnalyzerArchiveLimits, AnalyzerInstallError, AnalyzerInstallManager,
    AnalyzerInstallOutcome, AnalyzerInstallSpec,
};
use lzma_rust2::{XzOptions, XzWriter};
use sha2::{Digest, Sha256};
use tar::{Builder, Header};
use tempfile::tempdir;

fn checksum(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn resource() -> gla_japanese::AnalyzerArchiveResource {
    let mut builder = Builder::new(Vec::new());
    for (path, bytes) in [
        ("ipadic-mecab-2_7_0/COPYING", b"license".as_slice()),
        ("ipadic-mecab-2_7_0/NOTICE", b"notice".as_slice()),
        (
            "ipadic-mecab-2_7_0/system.dic.zst",
            b"synthetic-dictionary".as_slice(),
        ),
    ] {
        let mut header = Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, path, bytes).unwrap();
    }
    builder.finish().unwrap();
    let tar = builder.into_inner().unwrap();
    let mut writer = XzWriter::new(Vec::new(), XzOptions::with_preset(1)).unwrap();
    writer.write_all(&tar).unwrap();
    let archive = writer.finish().unwrap();
    let directory = tempdir().unwrap();
    let path = directory.path().join("resource.tar.xz");
    fs::write(&path, &archive).unwrap();
    AnalyzerArchiveImporter::new(AnalyzerArchiveLimits::for_tests())
        .inspect(
            &path,
            &checksum(&archive),
            &checksum(b"synthetic-dictionary"),
        )
        .unwrap()
}

#[test]
fn analyzer_install_is_idempotent_private_and_activated_atomically() {
    let root = tempdir().unwrap();
    let manager = AnalyzerInstallManager::new(root.path()).unwrap();
    let resource = resource();
    let spec = AnalyzerInstallSpec::new(
        "vibrato-0.5.2-ipadic-2.7.0".to_owned(),
        checksum(resource.dictionary()),
    )
    .unwrap();

    assert_eq!(
        manager.install(&spec, &resource).unwrap(),
        AnalyzerInstallOutcome::Installed
    );
    assert_eq!(
        manager.install(&spec, &resource).unwrap(),
        AnalyzerInstallOutcome::AlreadyInstalled
    );
    assert_eq!(manager.active_version().unwrap(), None);
    manager.activate(&spec).unwrap();
    assert_eq!(
        manager.active_version().unwrap().as_deref(),
        Some(spec.version())
    );
    let path = manager.active_dictionary_path(&spec).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().len(), 20);
    assert!(path.with_file_name("COPYING").is_file());
    assert!(path.with_file_name("NOTICE").is_file());
}

#[test]
fn corrupt_or_unsafe_analyzer_versions_are_never_activated() {
    assert!(AnalyzerInstallSpec::new("../escape".to_owned(), "0".repeat(64)).is_err());
    let root = tempdir().unwrap();
    let manager = AnalyzerInstallManager::new(root.path()).unwrap();
    let resource = resource();
    let spec = AnalyzerInstallSpec::new("v1".to_owned(), checksum(resource.dictionary())).unwrap();
    manager.install(&spec, &resource).unwrap();
    let dictionary = root.path().join("analyzer/versions/v1/system.dic.zst");
    let mut permissions = fs::metadata(&dictionary).unwrap().permissions();
    use std::os::unix::fs::PermissionsExt;
    permissions.set_mode(0o600);
    fs::set_permissions(&dictionary, permissions).unwrap();
    fs::write(dictionary, b"corrupt").unwrap();
    assert!(matches!(
        manager.activate(&spec),
        Err(AnalyzerInstallError::ReinstallRequired)
    ));
    assert_eq!(manager.active_version().unwrap(), None);
}

#[test]
fn disable_remove_and_restart_reconciliation_are_explicit() {
    let root = tempdir().unwrap();
    let manager = AnalyzerInstallManager::new(root.path()).unwrap();
    let resource = resource();
    let spec = AnalyzerInstallSpec::new("v1".to_owned(), checksum(resource.dictionary())).unwrap();
    manager.install(&spec, &resource).unwrap();
    manager.activate(&spec).unwrap();

    assert!(matches!(
        manager.remove(&spec),
        Err(AnalyzerInstallError::ActiveVersion)
    ));
    manager.disable().unwrap();
    assert!(manager.installed_dictionary_path(&spec).unwrap().is_file());
    manager.remove(&spec).unwrap();
    assert!(matches!(
        manager.installed_dictionary_path(&spec),
        Err(AnalyzerInstallError::NotInstalled)
    ));

    fs::create_dir(root.path().join("analyzer/.staging-abandoned")).unwrap();
    fs::write(root.path().join("analyzer/.active-abandoned"), b"v1").unwrap();
    assert_eq!(manager.reconcile().unwrap(), 2);
    assert_eq!(manager.reconcile().unwrap(), 0);
}
