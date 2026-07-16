use std::fs;

use gla_dictionary::{
    CancellationToken, DictionaryIndexSpec, DictionaryInstallManager, DictionaryLegalMaterial,
    InstallError, InstallOutcome, SimplifiedChineseConverter, WiktionaryImporter, WiktionaryLimits,
    WiktionarySource,
};
use sha2::{Digest, Sha256};
use tempfile::tempdir;

fn normalized_fixture() -> (tempfile::TempDir, gla_dictionary::WiktionaryImport, String) {
    let directory = tempdir().unwrap();
    let path = directory.path().join("source.jsonl");
    let source = concat!(
        r#"{"word":"辭書","lang_code":"ja","lang":"日語","pos":"noun","senses":[{"id":"sense-1","glosses":["詞典"]}]}"#,
        "\n",
    );
    fs::write(&path, source).unwrap();
    let checksum: String = Sha256::digest(source.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let converter = SimplifiedChineseConverter::new().unwrap();
    let imported = WiktionaryImporter::new(WiktionaryLimits::for_tests())
        .inspect(
            &[WiktionarySource::new(&path, &checksum, "日語")],
            &converter,
        )
        .unwrap();
    (directory, imported, checksum)
}

fn legal() -> DictionaryLegalMaterial {
    DictionaryLegalMaterial::new(
        "CC-BY-SA-4.0".to_owned(),
        b"synthetic license fixture".to_vec(),
        "Synthetic attribution fixture; modified".to_owned(),
    )
    .unwrap()
}

fn spec(version: &str, checksum: &str) -> DictionaryIndexSpec {
    DictionaryIndexSpec::new(
        "dict-ja-zh-wiktionary".to_owned(),
        version.to_owned(),
        checksum.to_owned(),
        "1".repeat(64),
    )
    .unwrap()
}

#[test]
fn install_activate_disable_and_explicit_remove_are_separate_operations() {
    let root = tempdir().unwrap();
    let manager = DictionaryInstallManager::new(root.path()).unwrap();
    let (_source, imported, checksum) = normalized_fixture();
    let spec = spec("v1", &checksum);
    let cancellation = CancellationToken::new();

    assert_eq!(
        manager
            .install(&spec, imported.dictionary(), &legal(), &cancellation)
            .unwrap(),
        InstallOutcome::Installed
    );
    assert_eq!(
        manager
            .install(&spec, imported.dictionary(), &legal(), &cancellation)
            .unwrap(),
        InstallOutcome::AlreadyInstalled
    );
    assert_eq!(
        manager.active_version("dict-ja-zh-wiktionary").unwrap(),
        None
    );

    manager.activate(&spec).unwrap();
    assert_eq!(
        manager
            .active_version("dict-ja-zh-wiktionary")
            .unwrap()
            .as_deref(),
        Some("v1")
    );
    let reader = manager.open_active(&spec).unwrap();
    assert_eq!(reader.entry_count(), 1);
    assert!(matches!(
        manager.remove(&spec),
        Err(InstallError::ActiveVersion)
    ));

    manager.disable("dict-ja-zh-wiktionary").unwrap();
    assert_eq!(
        manager.active_version("dict-ja-zh-wiktionary").unwrap(),
        None
    );
    assert_eq!(reader.entry_count(), 1);
    manager.remove(&spec).unwrap();
    assert!(matches!(
        manager.activate(&spec),
        Err(InstallError::NotInstalled)
    ));
}

#[test]
fn cancelled_upgrade_preserves_active_version_and_restart_removes_staging() {
    let root = tempdir().unwrap();
    let manager = DictionaryInstallManager::new(root.path()).unwrap();
    let (_source, imported, checksum) = normalized_fixture();
    let v1 = spec("v1", &checksum);
    let v2 = spec("v2", &checksum);
    let cancellation = CancellationToken::new();
    manager
        .install(&v1, imported.dictionary(), &legal(), &cancellation)
        .unwrap();
    manager.activate(&v1).unwrap();

    cancellation.cancel();
    assert!(matches!(
        manager.install(&v2, imported.dictionary(), &legal(), &cancellation),
        Err(InstallError::Cancelled)
    ));
    assert_eq!(
        manager
            .active_version("dict-ja-zh-wiktionary")
            .unwrap()
            .as_deref(),
        Some("v1")
    );

    let abandoned = root
        .path()
        .join("dictionaries/dict-ja-zh-wiktionary/.staging-abandoned");
    fs::create_dir_all(&abandoned).unwrap();
    fs::write(abandoned.join("partial"), b"partial").unwrap();
    assert_eq!(manager.reconcile().unwrap(), 1);
    assert!(!abandoned.exists());
}

#[test]
fn unsafe_identifiers_cannot_escape_the_private_resource_root() {
    for value in ["../escape", "nested/path", ".", "..", "UPPER", ""] {
        assert!(
            DictionaryIndexSpec::new(
                value.to_owned(),
                "v1".to_owned(),
                "0".repeat(64),
                "1".repeat(64),
            )
            .is_err()
        );
        assert!(
            DictionaryIndexSpec::new(
                "safe".to_owned(),
                value.to_owned(),
                "0".repeat(64),
                "1".repeat(64),
            )
            .is_err()
        );
    }
}
