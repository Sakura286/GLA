mod paths;
mod profile;
mod reader;
mod recognition_dedup;

pub use paths::{AppPaths, PathError};
pub use profile::{GameProfileConfig, ProfileDocumentError};
pub use reader::{ReaderEvent, ReaderWorker, ReaderWorkerError};
pub use recognition_dedup::RecognitionDeduplicator;
