//! Data-tab bridge endpoints: backup status, manual archive export and
//! restore with cooperative cancellation.
//!
//! Export and restore run as one-at-a-time jobs behind a process-global
//! guard; the UI polls `data_job_state` and cancels through
//! `cancel_data_job`. Restore additionally requires the reader to be fully
//! stopped and drops every stale in-memory handle afterwards.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use gla_application::{AppPaths, ArchiveError, ExportError, RestoreError, ARCHIVE_LIMITS};
use gla_domain::Timestamp;
use gla_storage_sqlite::{
    latest_failed_backup, latest_successful_backup_finished_at, open_connection, run_migrations,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupStatusDto {
    pub last_success_at: Option<String>,
    pub last_failure_at: Option<String>,
    pub last_failure_reason: Option<String>,
    pub retained_backups: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReportDto {
    pub destination: String,
    pub member_count: u32,
    pub media_included: u32,
    pub media_missing: u32,
    pub personal_dictionaries_included: u32,
    pub archive_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReportDto {
    pub restored_members: u32,
    pub media_restored: u32,
    pub safety_backup: String,
    pub resources_requiring_reinstall: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataJobStateDto {
    pub running: bool,
    pub kind: Option<String>,
}

struct DataJobState {
    kind: Option<&'static str>,
    cancel: Arc<AtomicBool>,
}

fn data_job() -> &'static Mutex<DataJobState> {
    static STATE: OnceLock<Mutex<DataJobState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(DataJobState {
            kind: None,
            cancel: Arc::new(AtomicBool::new(false)),
        })
    })
}

/// Holds the one-at-a-time data job slot until the job returns.
struct DataJobGuard;

impl DataJobGuard {
    fn start(kind: &'static str) -> Result<(Self, Arc<AtomicBool>), String> {
        let mut state = data_job().lock().unwrap_or_else(PoisonError::into_inner);
        if state.kind.is_some() {
            return Err("另一个数据任务正在进行".to_owned());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        state.kind = Some(kind);
        state.cancel = cancel.clone();
        Ok((Self, cancel))
    }
}

impl Drop for DataJobGuard {
    fn drop(&mut self) {
        let mut state = data_job().lock().unwrap_or_else(PoisonError::into_inner);
        state.kind = None;
        state.cancel = Arc::new(AtomicBool::new(false));
    }
}

pub fn data_job_state() -> DataJobStateDto {
    let state = data_job().lock().unwrap_or_else(PoisonError::into_inner);
    DataJobStateDto {
        running: state.kind.is_some(),
        kind: state.kind.map(str::to_owned),
    }
}

/// Asks the running export/restore to stop between safe units; the current
/// data stays untouched. Returns false when no job is running.
pub fn cancel_data_job() -> bool {
    let state = data_job().lock().unwrap_or_else(PoisonError::into_inner);
    if state.kind.is_some() {
        state.cancel.store(true, Ordering::Relaxed);
        true
    } else {
        false
    }
}

pub fn get_backup_status() -> Result<BackupStatusDto, String> {
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    let database_path = paths.data.join("gla.sqlite3");
    let mut connection = open_connection(&database_path).map_err(|error| error.to_string())?;
    run_migrations(&mut connection).map_err(|error| error.to_string())?;
    let last_success_at = latest_successful_backup_finished_at(&connection)
        .map_err(|error| error.to_string())?
        .map(|timestamp| timestamp.to_storage_string());
    let last_failure = latest_failed_backup(&connection).map_err(|error| error.to_string())?;
    let backup_dir = paths.state.join("backups");
    let retained_backups = std::fs::read_dir(&backup_dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    name.starts_with("gla-backup-") && name.ends_with(".sqlite3")
                })
                .count() as u32
        })
        .unwrap_or(0);
    Ok(BackupStatusDto {
        last_success_at,
        last_failure_at: last_failure
            .as_ref()
            .map(|(timestamp, _)| timestamp.to_storage_string()),
        last_failure_reason: last_failure.map(|(_, reason)| reason),
        retained_backups,
    })
}

pub fn export_user_archive(destination_path: String) -> Result<ExportReportDto, String> {
    let (_guard, cancel) = DataJobGuard::start("export")?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    paths.prepare_private().map_err(|error| error.to_string())?;
    let report = gla_application::export_archive(
        &paths,
        Path::new(&destination_path),
        Timestamp::now(),
        Some(env!("CARGO_PKG_VERSION")),
        &ARCHIVE_LIMITS,
        Some(cancel.as_ref()),
    )
    .map_err(export_error_message)?;
    Ok(ExportReportDto {
        destination: report.destination.to_string_lossy().into_owned(),
        member_count: report.member_count as u32,
        media_included: report.media_included as u32,
        media_missing: report.media_missing as u32,
        personal_dictionaries_included: report.personal_dictionaries_included as u32,
        archive_bytes: report.archive_bytes,
    })
}

pub fn restore_user_archive(archive_path: String) -> Result<RestoreReportDto, String> {
    let (_guard, cancel) = DataJobGuard::start("restore")?;
    let paths = AppPaths::current().map_err(|error| error.to_string())?;
    paths.prepare_private().map_err(|error| error.to_string())?;
    crate::api::reader::prepare_for_restore()?;
    let report = gla_application::restore_archive(
        &paths,
        Path::new(&archive_path),
        Timestamp::now(),
        &ARCHIVE_LIMITS,
        Some(cancel.as_ref()),
    )
    .map_err(restore_error_message)?;
    crate::api::review::clear_session_for_restore();
    Ok(RestoreReportDto {
        restored_members: report.restored_members as u32,
        media_restored: report.media_restored as u32,
        safety_backup: report.safety_backup,
        resources_requiring_reinstall: report.resources_requiring_reinstall,
    })
}

fn archive_error_message(error: &ArchiveError) -> String {
    match error {
        ArchiveError::UnsafePath => "压缩包包含不安全的路径".to_owned(),
        ArchiveError::DuplicatePath => "压缩包包含重复的条目".to_owned(),
        ArchiveError::AmbiguousPath => "压缩包包含容易混淆的条目路径".to_owned(),
        ArchiveError::NonRegularMember => "压缩包包含非普通文件的条目".to_owned(),
        ArchiveError::MemberTooLarge => "压缩包条目超出大小限制".to_owned(),
        ArchiveError::TooManyMembers => "压缩包条目数量超出限制".to_owned(),
        ArchiveError::ArchiveTooLarge => "压缩包超出总大小限制".to_owned(),
        ArchiveError::TruncatedArchive => "压缩包已损坏或不完整".to_owned(),
        ArchiveError::InvalidManifest => "压缩包清单无效".to_owned(),
        ArchiveError::UnlistedMember => "压缩包包含清单之外的条目".to_owned(),
        ArchiveError::MissingMember => "压缩包缺少清单列出的条目".to_owned(),
        ArchiveError::ChecksumMismatch => "压缩包内容校验失败".to_owned(),
        ArchiveError::EncryptedMember => "不支持加密的压缩包".to_owned(),
        ArchiveError::UnsupportedCompression => "压缩包使用了不支持的压缩方式".to_owned(),
        ArchiveError::UnsupportedArchiveVersion { .. } => {
            "压缩包格式版本不受支持，请升级应用".to_owned()
        }
        ArchiveError::UnsupportedDatabaseVersion { .. } => {
            "压缩包内的数据库版本过新，请升级应用".to_owned()
        }
        ArchiveError::MediaHashMismatch => "压缩包内的截图内容校验失败".to_owned(),
        ArchiveError::InvalidDatabase(_) => "压缩包内的数据库未通过完整性检查".to_owned(),
        ArchiveError::Io(error) => error.to_string(),
    }
}

fn export_error_message(error: ExportError) -> String {
    match error {
        ExportError::Archive(archive) => archive_error_message(&archive),
        ExportError::Cancelled => "导出已取消".to_owned(),
        ExportError::DestinationExists => "目标文件已存在，请选择其他文件名".to_owned(),
        ExportError::InventoryChanged => "导出期间数据文件发生变化，请重试".to_owned(),
        ExportError::NotRegularFile => "数据目录包含异常文件，导出已中止".to_owned(),
        technical => technical.to_string(),
    }
}

fn restore_error_message(error: RestoreError) -> String {
    match error {
        RestoreError::Archive(archive) => archive_error_message(&archive),
        RestoreError::Cancelled => "恢复已取消".to_owned(),
        RestoreError::RestoreInProgress => "上一个恢复任务尚未完成，请重启应用".to_owned(),
        RestoreError::InvalidJournal => "恢复日志损坏，请重启应用后重试".to_owned(),
        RestoreError::RollbackImpossible => {
            "恢复失败且无法自动回滚，请从恢复前自动创建的安全备份手动恢复".to_owned()
        }
        technical => technical.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_job_guard_allows_one_job_at_a_time() {
        let (first, _) = DataJobGuard::start("export").unwrap();
        assert!(DataJobGuard::start("restore").is_err());
        assert!(data_job_state().running);
        assert!(cancel_data_job());
        drop(first);
        assert!(!data_job_state().running);
        assert!(!cancel_data_job());
    }

    #[test]
    fn archive_errors_are_localized_for_restore_users() {
        assert_eq!(
            archive_error_message(&ArchiveError::TruncatedArchive),
            "压缩包已损坏或不完整"
        );
        assert_eq!(
            archive_error_message(&ArchiveError::UnsupportedArchiveVersion {
                found: 2,
                supported: 1
            }),
            "压缩包格式版本不受支持，请升级应用"
        );
    }
}
