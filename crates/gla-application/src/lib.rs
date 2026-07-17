mod analysis;
mod backup;
mod collection;
mod language;
mod lookup;
mod paths;
mod profile;
mod reader;
mod recognition_dedup;
mod resources;
mod retained_crop;
mod review;

pub use analysis::{AnalysisLimits, AnalysisServiceError, CompletedAnalysis, analyze_revision};
pub use backup::{
    BackupRunOutcome, BackupService, BackupServiceError, BackupTrigger, RETAINED_BACKUP_COUNT,
};
pub use collection::{
    CollectionError, CollectionInputError, CollectionOutcome, CollectionRequest, CollectionResult,
    DictionarySourceInfo, collect_vocabulary, uncollect_vocabulary,
    validate_collection_token_revision,
};
pub use language::{InstalledLanguageError, load_phase5_analyzer, open_phase5_dictionary};
pub use lookup::build_lookup_candidates;
pub use paths::{AppPaths, PathError};
pub use profile::{GameProfileConfig, ProfileDocumentError};
pub use reader::{ReaderEvent, ReaderWorker, ReaderWorkerError};
pub use recognition_dedup::RecognitionDeduplicator;
pub use resources::{
    Phase5InstallResult, Phase5ResourceError, Phase5ResourceInstaller, ResourceInstallProgress,
    ResourceInstallStage, phase5_active_versions, phase5_analyzer_spec,
    phase5_dictionary_source_info, phase5_dictionary_spec,
};
pub use retained_crop::{CropCleanupReport, PromotedCrop, RetainedCropCache, RetainedCropError};
pub use review::{AppliedReview, ReviewError, ReviewPrompt, ReviewSession, StudyClock};
