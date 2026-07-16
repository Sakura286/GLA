use gla_dictionary::{DictionaryIndex, DictionaryInstallManager};
use gla_japanese::{AnalyzerDescriptor, AnalyzerInstallManager, VibratoAnalyzer};
use thiserror::Error;

use crate::{AppPaths, phase5_active_versions, phase5_analyzer_spec, phase5_dictionary_spec};

const ANALYZER_CONFIG_HASH: &str =
    "55138d0659ed97785577fea58e2f40a62253996691f05d322b7081d67c6654b1";

#[derive(Debug, Error)]
pub enum InstalledLanguageError {
    #[error(
        "Japanese analyzer resource is unavailable or corrupt; reinstall Phase 5 language resources"
    )]
    AnalyzerUnavailable,
    #[error(
        "Chinese dictionary index is unavailable or corrupt; reinstall Phase 5 language resources"
    )]
    DictionaryUnavailable,
}

pub fn load_phase5_analyzer(paths: &AppPaths) -> Result<VibratoAnalyzer, InstalledLanguageError> {
    let spec = phase5_analyzer_spec();
    let active =
        phase5_active_versions(paths).map_err(|_| InstalledLanguageError::AnalyzerUnavailable)?;
    if active.as_ref().map(|versions| versions.0.as_str()) != Some(spec.version()) {
        return Err(InstalledLanguageError::AnalyzerUnavailable);
    }
    let manager = AnalyzerInstallManager::new(paths.data.join("resources"))
        .map_err(|_| InstalledLanguageError::AnalyzerUnavailable)?;
    let dictionary = manager
        .installed_dictionary_path(&spec)
        .map_err(|_| InstalledLanguageError::AnalyzerUnavailable)?;
    let descriptor = AnalyzerDescriptor::new(
        "vibrato-0.5.2".to_owned(),
        "82a6da70bb4a17be70f20ff44f650f9ad1d2b0b4fcb2f39c17fc797f92d0ab75".to_owned(),
        ANALYZER_CONFIG_HASH.to_owned(),
    )
    .map_err(|_| InstalledLanguageError::AnalyzerUnavailable)?;
    VibratoAnalyzer::load(dictionary, descriptor)
        .map_err(|_| InstalledLanguageError::AnalyzerUnavailable)
}

pub fn open_phase5_dictionary(paths: &AppPaths) -> Result<DictionaryIndex, InstalledLanguageError> {
    let spec = phase5_dictionary_spec();
    let active =
        phase5_active_versions(paths).map_err(|_| InstalledLanguageError::DictionaryUnavailable)?;
    if active.as_ref().map(|versions| versions.1.as_str()) != Some(spec.version()) {
        return Err(InstalledLanguageError::DictionaryUnavailable);
    }
    let manager = DictionaryInstallManager::new(paths.data.join("resources"))
        .map_err(|_| InstalledLanguageError::DictionaryUnavailable)?;
    manager
        .open_installed(&spec)
        .map_err(|_| InstalledLanguageError::DictionaryUnavailable)
}
