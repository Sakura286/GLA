use gla_application::{
    AppPaths, InstalledLanguageError, load_phase5_analyzer, open_phase5_dictionary,
};

#[test]
fn missing_installed_resources_return_actionable_errors() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths {
        config: root.path().join("config"),
        data: root.path().join("data"),
        state: root.path().join("state"),
        cache: root.path().join("cache"),
        runtime: None,
    };

    assert!(matches!(
        load_phase5_analyzer(&paths),
        Err(InstalledLanguageError::AnalyzerUnavailable)
    ));
    assert!(matches!(
        open_phase5_dictionary(&paths),
        Err(InstalledLanguageError::DictionaryUnavailable)
    ));
}
