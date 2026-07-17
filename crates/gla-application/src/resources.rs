use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use gla_dictionary::{
    CancellationToken, DictionaryIndexSpec, DictionaryInstallManager, DictionaryLegalMaterial,
    DownloadRequest, ResourceDownloader, SimplifiedChineseConverter, UreqDownloadTransport,
    WIKTIONARY_CC_BY_SA_4_0, WiktionaryImporter, WiktionaryLimits, WiktionarySource,
};
use gla_japanese::{
    AnalyzerArchiveImporter, AnalyzerArchiveLimits, AnalyzerInstallManager, AnalyzerInstallSpec,
};
use thiserror::Error;

use crate::{AppPaths, DictionarySourceInfo};

const ANALYZER_ARCHIVE_SHA: &str =
    "4764f983b7c3a9e1cb6a5ee945e00558efd812980e0dad61224f63ee3b0475d9";
const ANALYZER_DICTIONARY_SHA: &str =
    "82a6da70bb4a17be70f20ff44f650f9ad1d2b0b4fcb2f39c17fc797f92d0ab75";
const WIKTIONARY_SIMPLIFIED_SHA: &str =
    "2e67f84a8ba4dc15f55638cd61fb775875b3b2f61b118e1550d0f13c78f5d48f";
const WIKTIONARY_TRADITIONAL_SHA: &str =
    "fcf1afdad550ed7280d8c5f0233e6b185c573e58136dc9597830f14d8b683a60";
const WIKTIONARY_COMBINED_SHA: &str =
    "e4399ccbf35bfbc782adc6b87c4f111a19520132e50c2ee9fabffbdf0e3a4e9a";
const WIKTIONARY_TRANSFORM_SHA: &str =
    "228508db8fe2fcca8fd0fa05fb512caa7dfd225a0f7256b983ec8fe708f17676";
const PHASE5_DICTIONARY_LICENSE: &str = "CC-BY-SA-4.0";
const PHASE5_DICTIONARY_FALLBACK_ATTRIBUTION_URL: &str = "https://zh.wiktionary.org/";
static ACTIVE_SET_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Provenance stamped onto every sense snapshot collected from the embedded
/// Phase 5 dictionary. The transform hash pins the exact import and
/// normalization pipeline also recorded in the installed index metadata.
pub fn phase5_dictionary_source_info() -> DictionarySourceInfo {
    DictionarySourceInfo {
        source_license: PHASE5_DICTIONARY_LICENSE.to_owned(),
        fallback_attribution_url: PHASE5_DICTIONARY_FALLBACK_ATTRIBUTION_URL.to_owned(),
        transform_metadata_json: serde_json::json!({
            "transform_config_hash": WIKTIONARY_TRANSFORM_SHA,
        })
        .to_string(),
    }
}

pub fn phase5_analyzer_spec() -> AnalyzerInstallSpec {
    AnalyzerInstallSpec::new(
        "vibrato-0.5.2-ipadic-2.7.0".to_owned(),
        ANALYZER_DICTIONARY_SHA.to_owned(),
    )
    .expect("the embedded Phase 5 analyzer specification must be valid")
}

pub fn phase5_dictionary_spec() -> DictionaryIndexSpec {
    DictionaryIndexSpec::new(
        "dict-ja-zh-wiktionary".to_owned(),
        "zhwiktionary@2026-07-06".to_owned(),
        WIKTIONARY_COMBINED_SHA.to_owned(),
        WIKTIONARY_TRANSFORM_SHA.to_owned(),
    )
    .expect("the embedded Phase 5 dictionary specification must be valid")
}

pub fn phase5_active_versions(
    paths: &AppPaths,
) -> Result<Option<(String, String)>, Phase5ResourceError> {
    let contents = match fs::read_to_string(paths.data.join("resources/phase5-active")) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Phase5ResourceError::Paths),
    };
    let mut lines = contents.lines();
    let analyzer = lines.next().and_then(|line| line.strip_prefix("analyzer="));
    let dictionary = lines
        .next()
        .and_then(|line| line.strip_prefix("dictionary="));
    if analyzer.is_none()
        || dictionary.is_none()
        || analyzer == Some("")
        || dictionary == Some("")
        || lines.next().is_some()
    {
        return Err(Phase5ResourceError::Paths);
    }
    Ok(Some((
        analyzer.expect("checked above").to_owned(),
        dictionary.expect("checked above").to_owned(),
    )))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceInstallStage {
    DownloadAnalyzer,
    DownloadSimplifiedDictionary,
    DownloadTraditionalDictionary,
    VerifyAnalyzer,
    ImportDictionary,
    BuildIndexes,
    Activate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceInstallProgress {
    pub stage: ResourceInstallStage,
    pub completed: u64,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phase5InstallResult {
    analyzer_version: String,
    dictionary_version: String,
    dictionary_entries: usize,
}

impl Phase5InstallResult {
    pub fn analyzer_version(&self) -> &str {
        &self.analyzer_version
    }

    pub fn dictionary_version(&self) -> &str {
        &self.dictionary_version
    }

    pub const fn dictionary_entries(&self) -> usize {
        self.dictionary_entries
    }
}

#[derive(Debug, Error)]
pub enum Phase5ResourceError {
    #[error("application resource directories are unavailable")]
    Paths,
    #[error("resource operation was cancelled")]
    Cancelled,
    #[error("analyzer resource failed validation or installation: {0}")]
    Analyzer(String),
    #[error("dictionary resource failed validation or installation: {0}")]
    Dictionary(String),
    #[error("resource download failed: {0}")]
    Download(String),
}

pub struct Phase5ResourceInstaller {
    data_root: PathBuf,
    cache_root: PathBuf,
}

impl Phase5ResourceInstaller {
    pub fn new(paths: &AppPaths) -> Result<Self, Phase5ResourceError> {
        paths
            .prepare_private()
            .map_err(|_| Phase5ResourceError::Paths)?;
        let data_root = paths.data.join("resources");
        fs::create_dir_all(&data_root).map_err(|_| Phase5ResourceError::Paths)?;
        fs::set_permissions(&data_root, fs::Permissions::from_mode(0o700))
            .map_err(|_| Phase5ResourceError::Paths)?;
        Ok(Self {
            data_root,
            cache_root: paths.cache.join("resources/phase5"),
        })
    }

    pub fn download_and_install(
        &self,
        cancellation: &CancellationToken,
        mut progress: impl FnMut(ResourceInstallProgress),
    ) -> Result<Phase5InstallResult, Phase5ResourceError> {
        let downloader = ResourceDownloader::new(&self.cache_root)
            .map_err(|error| Phase5ResourceError::Download(error.to_string()))?;
        let analyzer = downloader
            .download(
                &DownloadRequest::new(
                    "https://github.com/daac-tools/vibrato/releases/download/v0.5.0/ipadic-mecab-2_7_0.tar.xz".to_owned(),
                    "ipadic-mecab-2_7_0.tar.xz".to_owned(),
                    ANALYZER_ARCHIVE_SHA.to_owned(),
                    7_704_680,
                )
                .map_err(|error| Phase5ResourceError::Download(error.to_string()))?,
                &UreqDownloadTransport,
                cancellation,
                |completed, total| progress(ResourceInstallProgress {
                    stage: ResourceInstallStage::DownloadAnalyzer,
                    completed,
                    total,
                }),
            )
            .map_err(|error| map_download_error(error.to_string()))?;
        let simplified = self.download_dictionary_file(
            &downloader,
            cancellation,
            ResourceInstallStage::DownloadSimplifiedDictionary,
            "https://kaikki.org/zhwiktionary/%E6%97%A5%E8%AF%AD/kaikki.org-dictionary-%E6%97%A5%E8%AF%AD.jsonl",
            "kaikki-ja-simplified.jsonl",
            WIKTIONARY_SIMPLIFIED_SHA,
            36_327_802,
            &mut progress,
        )?;
        let traditional = self.download_dictionary_file(
            &downloader,
            cancellation,
            ResourceInstallStage::DownloadTraditionalDictionary,
            "https://kaikki.org/zhwiktionary/%E6%97%A5%E8%AA%9E/kaikki.org-dictionary-%E6%97%A5%E8%AA%9E.jsonl",
            "kaikki-ja-traditional.jsonl",
            WIKTIONARY_TRADITIONAL_SHA,
            88_835_057,
            &mut progress,
        )?;
        self.install_offline(
            analyzer.path(),
            simplified.path(),
            traditional.path(),
            cancellation,
            progress,
        )
    }

    pub fn install_offline(
        &self,
        analyzer_archive: impl AsRef<Path>,
        simplified_dictionary: impl AsRef<Path>,
        traditional_dictionary: impl AsRef<Path>,
        cancellation: &CancellationToken,
        mut progress: impl FnMut(ResourceInstallProgress),
    ) -> Result<Phase5InstallResult, Phase5ResourceError> {
        check_cancelled(cancellation)?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::VerifyAnalyzer,
            completed: 0,
            total: 1,
        });
        let analyzer = AnalyzerArchiveImporter::new(AnalyzerArchiveLimits::default())
            .inspect(
                analyzer_archive,
                ANALYZER_ARCHIVE_SHA,
                ANALYZER_DICTIONARY_SHA,
            )
            .map_err(|error| Phase5ResourceError::Analyzer(error.to_string()))?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::VerifyAnalyzer,
            completed: 1,
            total: 1,
        });
        check_cancelled(cancellation)?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::ImportDictionary,
            completed: 0,
            total: 1,
        });
        let converter = SimplifiedChineseConverter::new()
            .map_err(|error| Phase5ResourceError::Dictionary(error.to_string()))?;
        let dictionary = WiktionaryImporter::new(WiktionaryLimits::default())
            .inspect_cancellable(
                &[
                    WiktionarySource::new(simplified_dictionary, WIKTIONARY_SIMPLIFIED_SHA, "日语"),
                    WiktionarySource::new(
                        traditional_dictionary,
                        WIKTIONARY_TRADITIONAL_SHA,
                        "日語",
                    ),
                ],
                &converter,
                || cancellation.is_cancelled(),
            )
            .map_err(|error| {
                if cancellation.is_cancelled() {
                    Phase5ResourceError::Cancelled
                } else {
                    Phase5ResourceError::Dictionary(error.to_string())
                }
            })?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::ImportDictionary,
            completed: 1,
            total: 1,
        });
        check_cancelled(cancellation)?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::BuildIndexes,
            completed: 0,
            total: 2,
        });
        let analyzer_spec = phase5_analyzer_spec();
        let analyzer_manager = AnalyzerInstallManager::new(&self.data_root)
            .map_err(|error| Phase5ResourceError::Analyzer(error.to_string()))?;
        analyzer_manager
            .install(&analyzer_spec, &analyzer)
            .map_err(|error| Phase5ResourceError::Analyzer(error.to_string()))?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::BuildIndexes,
            completed: 1,
            total: 2,
        });
        let dictionary_spec = phase5_dictionary_spec();
        let legal = DictionaryLegalMaterial::new(
            PHASE5_DICTIONARY_LICENSE.to_owned(),
            WIKTIONARY_CC_BY_SA_4_0.to_vec(),
            "Chinese Wiktionary contributors; extracted by wiktextract/kaikki.org; modified by GLA"
                .to_owned(),
        )
        .map_err(|error| Phase5ResourceError::Dictionary(error.to_string()))?;
        let dictionary_manager = DictionaryInstallManager::new(&self.data_root)
            .map_err(|error| Phase5ResourceError::Dictionary(error.to_string()))?;
        dictionary_manager
            .install(
                &dictionary_spec,
                dictionary.dictionary(),
                &legal,
                cancellation,
            )
            .map_err(|error| Phase5ResourceError::Dictionary(error.to_string()))?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::BuildIndexes,
            completed: 2,
            total: 2,
        });
        check_cancelled(cancellation)?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::Activate,
            completed: 0,
            total: 2,
        });
        check_cancelled(cancellation)?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::Activate,
            completed: 1,
            total: 2,
        });
        self.activate_set(&analyzer_spec, &dictionary_spec)?;
        progress(ResourceInstallProgress {
            stage: ResourceInstallStage::Activate,
            completed: 2,
            total: 2,
        });
        Ok(Phase5InstallResult {
            analyzer_version: analyzer_spec.version().to_owned(),
            dictionary_version: dictionary_spec.version().to_owned(),
            dictionary_entries: dictionary.dictionary().entries().len(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn download_dictionary_file(
        &self,
        downloader: &ResourceDownloader,
        cancellation: &CancellationToken,
        stage: ResourceInstallStage,
        url: &str,
        name: &str,
        checksum: &str,
        bytes: u64,
        progress: &mut impl FnMut(ResourceInstallProgress),
    ) -> Result<gla_dictionary::DownloadResult, Phase5ResourceError> {
        downloader
            .download(
                &DownloadRequest::new(url.to_owned(), name.to_owned(), checksum.to_owned(), bytes)
                    .map_err(|error| Phase5ResourceError::Download(error.to_string()))?,
                &UreqDownloadTransport,
                cancellation,
                |completed, total| {
                    progress(ResourceInstallProgress {
                        stage,
                        completed,
                        total,
                    });
                },
            )
            .map_err(|error| map_download_error(error.to_string()))
    }

    fn activate_set(
        &self,
        analyzer: &AnalyzerInstallSpec,
        dictionary: &DictionaryIndexSpec,
    ) -> Result<(), Phase5ResourceError> {
        let sequence = ACTIVE_SET_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = self
            .data_root
            .join(format!(".phase5-active-{}-{sequence}", std::process::id()));
        let final_path = self.data_root.join("phase5-active");
        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temporary)
                .map_err(|_| Phase5ResourceError::Paths)?;
            writeln!(file, "analyzer={}", analyzer.version())
                .map_err(|_| Phase5ResourceError::Paths)?;
            writeln!(file, "dictionary={}", dictionary.version())
                .map_err(|_| Phase5ResourceError::Paths)?;
            file.sync_all().map_err(|_| Phase5ResourceError::Paths)?;
            fs::rename(&temporary, &final_path).map_err(|_| Phase5ResourceError::Paths)?;
            fs::File::open(&self.data_root)
                .and_then(|directory| directory.sync_all())
                .map_err(|_| Phase5ResourceError::Paths)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }
}

fn check_cancelled(cancellation: &CancellationToken) -> Result<(), Phase5ResourceError> {
    if cancellation.is_cancelled() {
        Err(Phase5ResourceError::Cancelled)
    } else {
        Ok(())
    }
}

fn map_download_error(message: String) -> Phase5ResourceError {
    if message.contains("cancelled") {
        Phase5ResourceError::Cancelled
    } else {
        Phase5ResourceError::Download(message)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn phase5_resource_set_uses_one_private_atomic_marker() {
        let root = tempdir().unwrap();
        let paths = AppPaths {
            config: root.path().join("config"),
            data: root.path().join("data"),
            state: root.path().join("state"),
            cache: root.path().join("cache"),
            runtime: None,
        };
        let installer = Phase5ResourceInstaller::new(&paths).unwrap();
        let analyzer = phase5_analyzer_spec();
        let dictionary = phase5_dictionary_spec();

        installer.activate_set(&analyzer, &dictionary).unwrap();

        assert_eq!(
            phase5_active_versions(&paths).unwrap(),
            Some((
                analyzer.version().to_owned(),
                dictionary.version().to_owned()
            ))
        );
        assert_eq!(
            fs::metadata(paths.data.join("resources/phase5-active"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }

    #[test]
    fn phase5_dictionary_source_info_matches_the_installed_dictionary_identity() {
        let info = phase5_dictionary_source_info();

        assert_eq!(info.source_license, "CC-BY-SA-4.0");
        assert_eq!(info.fallback_attribution_url, "https://zh.wiktionary.org/");
        let metadata: serde_json::Value =
            serde_json::from_str(&info.transform_metadata_json).unwrap();
        assert_eq!(
            metadata["transform_config_hash"],
            serde_json::Value::String(WIKTIONARY_TRANSFORM_SHA.to_owned())
        );
        assert_eq!(phase5_dictionary_source_info(), info);
    }
}
