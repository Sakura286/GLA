use std::sync::{Mutex, OnceLock};
use std::thread;

use gla_application::{
    phase5_active_versions, phase5_analyzer_spec, phase5_dictionary_spec, AppPaths,
    Phase5ResourceInstaller, ResourceInstallProgress, ResourceInstallStage,
};
use gla_dictionary::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceStatusDto {
    pub state: String,
    pub stage: Option<String>,
    pub completed: u64,
    pub total: u64,
    pub message: String,
}

struct ResourceTaskState {
    status: ResourceStatusDto,
    cancellation: Option<CancellationToken>,
}

fn initial_state() -> ResourceTaskState {
    ResourceTaskState {
        status: ResourceStatusDto {
            state: "not_installed".to_owned(),
            stage: None,
            completed: 0,
            total: 0,
            message: "Phase 5 语言资源尚未安装".to_owned(),
        },
        cancellation: None,
    }
}

fn resource_state() -> &'static Mutex<ResourceTaskState> {
    static STATE: OnceLock<Mutex<ResourceTaskState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(initial_state()))
}

fn lock_state() -> std::sync::MutexGuard<'static, ResourceTaskState> {
    resource_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn phase5_resource_status() -> ResourceStatusDto {
    let mut state = lock_state();
    if state.status.state == "not_installed" && installed_on_disk() {
        state.status.state = "ready".to_owned();
        state.status.message = "Phase 5 语言资源已安装".to_owned();
    }
    state.status.clone()
}

pub fn start_phase5_resource_download() -> Result<(), String> {
    start_task(None)
}

pub fn start_phase5_resource_offline_install(
    analyzer_archive_path: String,
    simplified_dictionary_path: String,
    traditional_dictionary_path: String,
) -> Result<(), String> {
    if analyzer_archive_path.is_empty()
        || simplified_dictionary_path.is_empty()
        || traditional_dictionary_path.is_empty()
    {
        return Err("离线导入需要三个资源文件路径".to_owned());
    }
    start_task(Some((
        analyzer_archive_path,
        simplified_dictionary_path,
        traditional_dictionary_path,
    )))
}

pub fn cancel_phase5_resource_install() -> bool {
    let state = lock_state();
    if let Some(cancellation) = &state.cancellation {
        cancellation.cancel();
        true
    } else {
        false
    }
}

fn start_task(offline: Option<(String, String, String)>) -> Result<(), String> {
    let cancellation = CancellationToken::new();
    {
        let mut state = lock_state();
        if state.cancellation.is_some() {
            return Err("已有资源安装任务正在运行".to_owned());
        }
        state.status = ResourceStatusDto {
            state: "working".to_owned(),
            stage: Some("preparing".to_owned()),
            completed: 0,
            total: 1,
            message: "正在准备 Phase 5 语言资源".to_owned(),
        };
        state.cancellation = Some(cancellation.clone());
    }
    thread::spawn(move || {
        let result = (|| {
            let paths = AppPaths::current().map_err(|error| error.to_string())?;
            let installer =
                Phase5ResourceInstaller::new(&paths).map_err(|error| error.to_string())?;
            let update = |progress| update_progress(progress);
            match offline {
                Some((analyzer, simplified, traditional)) => installer
                    .install_offline(analyzer, simplified, traditional, &cancellation, update)
                    .map_err(|error| error.to_string()),
                None => installer
                    .download_and_install(&cancellation, update)
                    .map_err(|error| error.to_string()),
            }
        })();
        let mut state = lock_state();
        state.cancellation = None;
        match result {
            Ok(result) => {
                state.status = ResourceStatusDto {
                    state: "ready".to_owned(),
                    stage: Some("complete".to_owned()),
                    completed: 1,
                    total: 1,
                    message: format!(
                        "语言资源已就绪（{} 个词典条目）",
                        result.dictionary_entries()
                    ),
                };
            }
            Err(message) if cancellation.is_cancelled() => {
                state.status = ResourceStatusDto {
                    state: "cancelled".to_owned(),
                    stage: None,
                    completed: 0,
                    total: 0,
                    message: "资源安装已取消，原活动版本未变".to_owned(),
                };
            }
            Err(message) => {
                state.status = ResourceStatusDto {
                    state: "error".to_owned(),
                    stage: None,
                    completed: 0,
                    total: 0,
                    message,
                };
            }
        }
    });
    Ok(())
}

fn update_progress(progress: ResourceInstallProgress) {
    let mut state = lock_state();
    state.status.stage = Some(stage_name(progress.stage).to_owned());
    state.status.completed = progress.completed;
    state.status.total = progress.total;
    state.status.message = stage_message(progress.stage).to_owned();
}

fn stage_name(stage: ResourceInstallStage) -> &'static str {
    match stage {
        ResourceInstallStage::DownloadAnalyzer => "download_analyzer",
        ResourceInstallStage::DownloadSimplifiedDictionary => "download_dictionary_1",
        ResourceInstallStage::DownloadTraditionalDictionary => "download_dictionary_2",
        ResourceInstallStage::VerifyAnalyzer => "verify_analyzer",
        ResourceInstallStage::ImportDictionary => "import_dictionary",
        ResourceInstallStage::BuildIndexes => "build_indexes",
        ResourceInstallStage::Activate => "activate",
    }
}

fn stage_message(stage: ResourceInstallStage) -> &'static str {
    match stage {
        ResourceInstallStage::DownloadAnalyzer => "正在下载日语分析资源",
        ResourceInstallStage::DownloadSimplifiedDictionary
        | ResourceInstallStage::DownloadTraditionalDictionary => "正在下载中日词典资源",
        ResourceInstallStage::VerifyAnalyzer => "正在校验日语分析资源",
        ResourceInstallStage::ImportDictionary => "正在导入中日词典",
        ResourceInstallStage::BuildIndexes => "正在构建离线索引",
        ResourceInstallStage::Activate => "正在原子切换活动版本",
    }
}

fn installed_on_disk() -> bool {
    AppPaths::current().is_ok_and(|paths| {
        phase5_active_versions(&paths).is_ok_and(|versions| {
            versions.is_some_and(|versions| {
                versions.0 == phase5_analyzer_spec().version()
                    && versions.1 == phase5_dictionary_spec().version()
            })
        })
    })
}
