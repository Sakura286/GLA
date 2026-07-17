use std::{
    fs::OpenOptions,
    path::Path,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

use gla_application::{
    AppPaths, GameProfileConfig, ReaderEvent, ReaderWorker, RecognitionDeduplicator,
    RetainedCropCache,
};
use gla_capture::{CaptureBackend, CaptureCapabilities, CaptureRequest, ChangeConfig, FrameFlow};
use gla_capture_linux::{
    register_manual_recognize_shortcut, GlobalShortcutRegistration, LinuxCaptureBackend,
    ShortcutRegistration,
};
use gla_domain::{
    CaptureSession, CaptureSessionId, Game, GameId, GameProfile, GameProfileId, NormalizedRegion,
    OcrRun, OcrRunId, Timestamp, Utterance, UtteranceId,
};
use gla_ocr::{encode_preview_png, MeikiModelPaths, MeikiOcrEngine};
use gla_storage_sqlite::{
    begin_write_transaction, open_connection, run_migrations, ReaderHistoryItem,
    SqliteCaptureSessionRepository, SqliteGameProfileRepository, SqliteGameRepository,
    SqliteReaderRepository, SqliteUtteranceRepository,
};
use rusqlite::{params, Connection};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderStatusDto {
    pub state: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct CaptureStartDto {
    pub window_selection: bool,
    pub restore_token_supported: bool,
    pub global_shortcut_supported: bool,
    pub manual_button_fallback: bool,
    pub restore_token: Option<String>,
    pub logical_width: Option<u32>,
    pub logical_height: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct FramePreviewDto {
    pub png_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct ReaderEventDto {
    pub kind: String,
    pub generation_id: u64,
    pub utterance_id: Option<String>,
    pub text: Option<String>,
    pub confidence: Option<f64>,
    pub elapsed_ms: Option<u64>,
    pub engine_name: Option<String>,
    pub model_version: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ReaderHistoryDto {
    pub utterance_id: String,
    pub original_text: String,
    pub current_text: String,
    pub revision_number: u32,
    pub captured_at: String,
    pub generation_id: u64,
    pub confidence: Option<f64>,
    pub elapsed_ms: u64,
    pub engine_name: String,
    pub model_version: String,
}

#[derive(Debug, Clone)]
pub struct GameProfileDto {
    pub game_title: String,
    pub platform_identifier: Option<String>,
    pub profile_name: String,
    pub region_x: f64,
    pub region_y: f64,
    pub region_width: f64,
    pub region_height: f64,
    pub sample_step: u32,
    pub mean_delta_threshold: u8,
    pub stable_for_ms: u64,
    pub restore_token: Option<String>,
}

struct ActiveCapture {
    frames: FrameFlow,
    game_id: GameId,
    session_id: CaptureSessionId,
    game_title: String,
    platform_identifier: Option<String>,
    restore_token: Option<String>,
    worker: Option<ReaderWorker>,
    profile: Option<GameProfileConfig>,
    recognition_deduplicator: RecognitionDeduplicator,
    shortcut: Option<std::sync::Arc<GlobalShortcutRegistration>>,
}

struct AppState {
    state: String,
    message: String,
    operation_in_progress: bool,
    backend: Option<LinuxCaptureBackend>,
    active: Option<ActiveCapture>,
    paths: Option<AppPaths>,
    connection: Option<Connection>,
    last_session_id: Option<CaptureSessionId>,
}

fn default_app_state() -> AppState {
    AppState {
        state: "idle".into(),
        message: "准备开始学习会话".into(),
        operation_in_progress: false,
        backend: None,
        active: None,
        paths: None,
        connection: None,
        last_session_id: None,
    }
}

fn app_state() -> &'static Mutex<AppState> {
    static STATE: OnceLock<Mutex<AppState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(default_app_state()))
}

fn lock_state() -> std::sync::MutexGuard<'static, AppState> {
    app_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn reader_status() -> ReaderStatusDto {
    let state = lock_state();
    ReaderStatusDto {
        state: state.state.clone(),
        message: state.message.clone(),
    }
}

pub async fn start_reader_capture(
    game_title: String,
    platform_identifier: Option<String>,
    restore_token: Option<String>,
) -> Result<CaptureStartDto, String> {
    if game_title.trim().is_empty() {
        return Err("游戏名称不能为空".into());
    }
    let (backend, paths, connection) = {
        let mut state = lock_state();
        if state.operation_in_progress || state.active.is_some() {
            return Err("已有捕获会话正在运行".into());
        }
        state.operation_in_progress = true;
        state.state = "selecting_source".into();
        state.message = "请在系统窗口中选择游戏窗口".into();
        (
            state.backend.take(),
            state.paths.take(),
            state.connection.take(),
        )
    };

    let result = start_reader_capture_inner(
        backend,
        paths,
        connection,
        game_title,
        platform_identifier,
        restore_token,
    )
    .await;
    if let Err(message) = &result {
        let mut state = lock_state();
        state.operation_in_progress = false;
        state.state = "error".into();
        state.message = message.clone();
    }
    result
}

async fn start_reader_capture_inner(
    backend: Option<LinuxCaptureBackend>,
    paths: Option<AppPaths>,
    connection: Option<Connection>,
    game_title: String,
    platform_identifier: Option<String>,
    restore_token: Option<String>,
) -> Result<CaptureStartDto, String> {
    let paths = match paths {
        Some(paths) => paths,
        None => AppPaths::current().map_err(|error| error.to_string())?,
    };
    paths.prepare_private().map_err(|error| error.to_string())?;
    crate::api::collection::expire_retained_crops(&paths);
    let mut connection = match connection {
        Some(connection) => connection,
        None => {
            let database_path = paths.data.join("gla.sqlite3");
            let mut connection =
                open_connection(&database_path).map_err(|error| error.to_string())?;
            run_migrations(&mut connection).map_err(|error| error.to_string())?;
            set_private_file_permissions(&database_path).map_err(|error| error.to_string())?;
            connection
        }
    };
    let mut backend = match backend {
        Some(backend) => backend,
        None => LinuxCaptureBackend::probe()
            .await
            .map_err(|error| error.to_string())?,
    };
    let capabilities = backend.capabilities();
    let started = match backend
        .start(CaptureRequest {
            restore_token,
            frame_queue_capacity: 2,
        })
        .await
    {
        Ok(started) => started,
        Err(error) => {
            let mut state = lock_state();
            state.backend = Some(backend);
            state.paths = Some(paths);
            state.connection = Some(connection);
            return Err(error.to_string());
        }
    };

    let now = Timestamp::now();
    let game_id = GameId::new();
    let session_id = CaptureSessionId::new();
    let persist_result = (|| {
        let game = Game::new(
            game_id,
            game_title.clone(),
            platform_identifier.clone(),
            now,
        )
        .map_err(|error| error.to_string())?;
        let session = CaptureSession::new(session_id, game_id, now, None);
        let transaction =
            begin_write_transaction(&mut connection).map_err(|error| error.to_string())?;
        SqliteGameRepository::create(&transaction, &game).map_err(|error| error.to_string())?;
        SqliteCaptureSessionRepository::create(&transaction, &session)
            .map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())
    })();
    if let Err(error) = persist_result {
        let _ = backend.stop().await;
        let mut state = lock_state();
        state.backend = Some(backend);
        state.paths = Some(paths);
        state.connection = Some(connection);
        return Err(error);
    }

    let (logical_width, logical_height) = started
        .logical_size
        .map_or((None, None), |(width, height)| (Some(width), Some(height)));
    let response = capture_start_dto(capabilities, &started, logical_width, logical_height);
    let mut state = lock_state();
    state.backend = Some(backend);
    state.paths = Some(paths);
    state.connection = Some(connection);
    state.last_session_id = Some(session_id);
    state.active = Some(ActiveCapture {
        frames: started.frames,
        game_id,
        session_id,
        game_title,
        platform_identifier,
        restore_token: started.restore_token,
        worker: None,
        profile: None,
        recognition_deduplicator: RecognitionDeduplicator::new(Duration::from_secs(5)),
        shortcut: None,
    });
    state.operation_in_progress = false;
    state.state = "selecting_region".into();
    state.message = "正在获取窗口预览，请框选对话区域".into();
    Ok(response)
}

fn capture_start_dto(
    capabilities: CaptureCapabilities,
    started: &gla_capture::CaptureStarted,
    logical_width: Option<u32>,
    logical_height: Option<u32>,
) -> CaptureStartDto {
    CaptureStartDto {
        window_selection: capabilities.window_selection,
        restore_token_supported: capabilities.restore_token,
        global_shortcut_supported: capabilities.global_shortcut,
        manual_button_fallback: capabilities.manual_button_fallback,
        restore_token: started.restore_token.clone(),
        logical_width,
        logical_height,
    }
}

pub fn reader_preview() -> Result<Option<FramePreviewDto>, String> {
    let mut state = lock_state();
    let active = state
        .active
        .as_mut()
        .ok_or_else(|| "没有活动的捕获会话".to_owned())?;
    if active.worker.is_some() {
        return Err("区域已确认，预览阶段已经结束".into());
    }
    let Some(frame) = active.frames.try_pop() else {
        return Ok(None);
    };
    let preview = encode_preview_png(&frame, 960, 640).map_err(|error| error.to_string())?;
    Ok(Some(FramePreviewDto {
        png_bytes: preview.png_bytes,
        width: preview.width,
        height: preview.height,
    }))
}

#[allow(clippy::too_many_arguments)]
pub async fn configure_reader_region(
    region_x: f64,
    region_y: f64,
    region_width: f64,
    region_height: f64,
    profile_name: String,
    sample_step: u32,
    mean_delta_threshold: u8,
    stable_for_ms: u64,
) -> Result<(), String> {
    let region = NormalizedRegion::new(region_x, region_y, region_width, region_height)
        .map_err(|error| error.to_string())?;
    let (frames, paths, game_id, game_title, platform_identifier, restore_token) = {
        let mut state = lock_state();
        if state.operation_in_progress {
            return Err("另一项 reader 操作仍在进行".into());
        }
        let active = state
            .active
            .as_ref()
            .ok_or_else(|| "没有活动的捕获会话".to_owned())?;
        if active.worker.is_some() {
            return Err("对话区域已经配置".into());
        }
        let paths = state
            .paths
            .clone()
            .ok_or_else(|| "XDG 路径尚未初始化".to_owned())?;
        let values = (
            active.frames.clone(),
            paths,
            active.game_id,
            active.game_title.clone(),
            active.platform_identifier.clone(),
            active.restore_token.clone(),
        );
        state.operation_in_progress = true;
        state.state = "loading_model".into();
        state.message = "正在校验并加载本地 OCR 模型".into();
        values
    };

    let result = (|| {
        let profile = GameProfileConfig::new(
            game_title,
            platform_identifier,
            profile_name,
            region,
            sample_step,
            mean_delta_threshold,
            stable_for_ms,
            restore_token,
        )
        .map_err(|error| error.to_string())?;
        let model_directory = paths.data.join("models/meikiocr-v0");
        let model_paths = MeikiModelPaths::from_directory(&model_directory).map_err(|error| {
            format!(
                "OCR 模型不可用：{error}。请将 manifest 中的两个 pinned ONNX 文件安装到 {}",
                model_directory.display()
            )
        })?;
        let engine = MeikiOcrEngine::load(&model_paths).map_err(|error| error.to_string())?;
        let config = ChangeConfig::new(
            sample_step,
            mean_delta_threshold,
            Duration::from_millis(stable_for_ms),
        )
        .map_err(|error| error.to_string())?;
        let worker = ReaderWorker::start(frames, region, config, engine);
        let json = profile.export_json().map_err(|error| error.to_string())?;
        write_private_atomic(&paths.config.join("active-game-profile-v1.json"), &json)
            .map_err(|error| error.to_string())?;
        Ok::<_, String>((profile, worker))
    })();

    let shortcut = if result.is_ok() {
        {
            let mut state = lock_state();
            state.message = "正在配置手动识别快捷键".into();
        }
        match register_manual_recognize_shortcut(None).await {
            ShortcutRegistration::Global(registration) => Some(std::sync::Arc::new(registration)),
            ShortcutRegistration::ApplicationButton(_) => None,
        }
    } else {
        None
    };

    let (profile, worker) = match result {
        Ok(values) => values,
        Err(error) => {
            let mut state = lock_state();
            state.operation_in_progress = false;
            state.state = "error".into();
            state.message = error.clone();
            return Err(error);
        }
    };
    let persistence_result = {
        let mut state = lock_state();
        let persistence_result = (|| {
            if state.active.is_none() {
                return Err("捕获会话在模型加载期间结束".to_owned());
            }
            let connection = state
                .connection
                .as_mut()
                .ok_or_else(|| "SQLite 尚未初始化".to_owned())?;
            let game_profile = GameProfile::new(
                GameProfileId::new(),
                game_id,
                profile.profile_name.clone(),
                region,
                Timestamp::now(),
            )
            .map_err(|error| error.to_string())?;
            let transaction =
                begin_write_transaction(connection).map_err(|error| error.to_string())?;
            SqliteGameProfileRepository::create(&transaction, &game_profile)
                .map_err(|error| error.to_string())?;
            transaction.commit().map_err(|error| error.to_string())?;
            Ok::<_, String>(())
        })();
        if let Err(error) = &persistence_result {
            state.operation_in_progress = false;
            state.state = "error".into();
            state.message = error.clone();
        }
        persistence_result
    };
    if let Err(error) = persistence_result {
        let _ = worker.stop();
        if let Some(shortcut) = shortcut {
            let _ = shortcut.close().await;
        }
        return Err(error);
    }

    let mut state = lock_state();
    if let Some(active) = state.active.as_mut() {
        active.worker = Some(worker);
        active.profile = Some(profile);
        active.shortcut = shortcut;
    } else {
        unreachable!("active capture was checked before persistence");
    }
    state.operation_in_progress = false;
    state.state = "monitoring".into();
    state.message = "正在等待对话区域稳定".into();
    Ok(())
}

pub fn poll_reader_event() -> Result<Option<ReaderEventDto>, String> {
    let mut state = lock_state();
    let event = {
        let active = state
            .active
            .as_ref()
            .ok_or_else(|| "没有活动的捕获会话".to_owned())?;
        let worker = active
            .worker
            .as_ref()
            .ok_or_else(|| "对话区域尚未配置".to_owned())?;
        worker.try_recv().map_err(|error| error.to_string())?
    };
    let Some(event) = event else {
        return Ok(None);
    };
    match event {
        ReaderEvent::CaptureClosed => {
            let message = "游戏窗口捕获已经结束；请停止会话后重新选择窗口".to_owned();
            state.state = "error".into();
            state.message = message.clone();
            Ok(Some(status_event("capture_closed", 0, Some(message))))
        }
        ReaderEvent::Changed(generation_id) => {
            state.state = "stabilizing".into();
            state.message = "检测到画面变化".into();
            Ok(Some(status_event("changed", generation_id, None)))
        }
        ReaderEvent::Stabilizing(generation_id) => {
            state.state = "stabilizing".into();
            state.message = "正在等待文字稳定".into();
            Ok(Some(status_event("stabilizing", generation_id, None)))
        }
        ReaderEvent::Recognizing(generation_id) => {
            state.state = "recognizing".into();
            state.message = "正在本地识别文字".into();
            Ok(Some(status_event("recognizing", generation_id, None)))
        }
        ReaderEvent::OcrFailed {
            generation_id,
            message,
        } => {
            state.state = "error".into();
            state.message = message.clone();
            Ok(Some(status_event(
                "ocr_failed",
                generation_id,
                Some(message),
            )))
        }
        ReaderEvent::Recognized {
            generation_id,
            result,
            retained_crop,
        } => {
            let elapsed_ms = u64::try_from(result.elapsed().as_millis())
                .map_err(|_| "OCR 耗时超出可显示范围".to_owned())?;
            if !result.text().is_empty()
                && !state
                    .active
                    .as_mut()
                    .expect("active capture checked above")
                    .recognition_deduplicator
                    .should_present(result.text(), Instant::now())
            {
                state.state = "monitoring".into();
                state.message = "已忽略短时间内的重复识别结果".into();
                return Ok(Some(ReaderEventDto {
                    kind: "duplicate".into(),
                    generation_id,
                    utterance_id: None,
                    text: Some(result.text().to_owned()),
                    confidence: result.confidence().map(f64::from),
                    elapsed_ms: Some(elapsed_ms),
                    engine_name: Some(result.engine_name().to_owned()),
                    model_version: Some(result.model_version().to_owned()),
                    message: Some("已忽略短时间内的重复识别结果".into()),
                }));
            }
            state.state = "present".into();
            state.message = if result.text().is_empty() {
                "当前稳定画面未识别到文字".into()
            } else {
                "识别完成".into()
            };
            let mut utterance_id = None;
            let mut message = None;
            if !result.text().is_empty() {
                let session_id = state
                    .active
                    .as_ref()
                    .expect("active capture checked above")
                    .session_id;
                let timestamp = Timestamp::now();
                let id = UtteranceId::new();
                let utterance =
                    Utterance::new(id, session_id, result.text().to_owned(), None, timestamp)
                        .map_err(|error| error.to_string())?;
                let run = OcrRun::new(
                    OcrRunId::new(),
                    id,
                    generation_id,
                    result.engine_name().to_owned(),
                    result.model_version().to_owned(),
                    result.confidence().map(f64::from),
                    elapsed_ms,
                    timestamp,
                )
                .map_err(|error| error.to_string())?;
                let connection = state
                    .connection
                    .as_mut()
                    .ok_or_else(|| "SQLite 尚未初始化".to_owned())?;
                SqliteReaderRepository::record_recognition(connection, &utterance, &run)
                    .map_err(|error| error.to_string())?;
                if let Some(crop) = retained_crop {
                    let cache_result = state
                        .paths
                        .as_ref()
                        .ok_or_else(|| "应用路径尚未初始化".to_owned())
                        .and_then(|paths| {
                            RetainedCropCache::new(&paths.cache)
                                .store(id, &crop.png_bytes)
                                .map(|_| ())
                                .map_err(|error| error.to_string())
                        });
                    if cache_result.is_err() {
                        message =
                            Some("识别已保存，但收藏截图缓存失败；仍可收藏为纯文本卡片".into());
                    }
                }
                utterance_id = Some(id.to_string());
            }
            Ok(Some(ReaderEventDto {
                kind: "recognized".into(),
                generation_id,
                utterance_id,
                text: Some(result.text().to_owned()),
                confidence: result.confidence().map(f64::from),
                elapsed_ms: Some(elapsed_ms),
                engine_name: Some(result.engine_name().to_owned()),
                model_version: Some(result.model_version().to_owned()),
                message,
            }))
        }
    }
}

pub fn request_reader_recognition() -> Result<u64, String> {
    let mut state = lock_state();
    let generation_id = state
        .active
        .as_ref()
        .and_then(|active| active.worker.as_ref())
        .ok_or_else(|| "对话区域尚未配置".to_owned())?
        .request_recognition()
        .map_err(|error| error.to_string())?;
    state.state = "recognizing".into();
    state.message = "正在识别最新画面".into();
    Ok(generation_id)
}

pub async fn wait_for_reader_shortcut() -> Result<(), String> {
    let shortcut = {
        let state = lock_state();
        state
            .active
            .as_ref()
            .and_then(|active| active.shortcut.clone())
            .ok_or_else(|| "全局快捷键不可用，请使用应用内“立即识别”按钮".to_owned())?
    };
    shortcut
        .next_activation()
        .await
        .map_err(|error| error.to_string())
}

fn status_event(kind: &str, generation_id: u64, message: Option<String>) -> ReaderEventDto {
    ReaderEventDto {
        kind: kind.into(),
        generation_id,
        utterance_id: None,
        text: None,
        confidence: None,
        elapsed_ms: None,
        engine_name: None,
        model_version: None,
        message,
    }
}

pub fn save_reader_correction(
    utterance_id: String,
    corrected_text: String,
) -> Result<ReaderHistoryDto, String> {
    if corrected_text.is_empty() {
        return Err("修正文不能为空".into());
    }
    let uuid = uuid::Uuid::parse_str(&utterance_id).map_err(|error| error.to_string())?;
    let utterance_id = UtteranceId::from_uuid(uuid);
    let mut state = lock_state();
    let session_id = state
        .active
        .as_ref()
        .map(|active| active.session_id)
        .or(state.last_session_id)
        .ok_or_else(|| "没有可用的阅读历史".to_owned())?;
    let connection = state
        .connection
        .as_mut()
        .ok_or_else(|| "SQLite 尚未初始化".to_owned())?;
    SqliteUtteranceRepository::append_revision(
        connection,
        utterance_id,
        corrected_text,
        "user_edit".into(),
        Timestamp::now(),
    )
    .map_err(|error| error.to_string())?;
    let history = SqliteReaderRepository::list_session(connection, session_id)
        .map_err(|error| error.to_string())?;
    history
        .into_iter()
        .find(|item| item.utterance_id == utterance_id)
        .map(history_dto)
        .ok_or_else(|| "修正后的台词未出现在阅读历史中".to_owned())
}

pub fn list_reader_history() -> Result<Vec<ReaderHistoryDto>, String> {
    let state = lock_state();
    let session_id = state
        .active
        .as_ref()
        .map(|active| active.session_id)
        .or(state.last_session_id)
        .ok_or_else(|| "没有可用的阅读历史".to_owned())?;
    let connection = state
        .connection
        .as_ref()
        .ok_or_else(|| "SQLite 尚未初始化".to_owned())?;
    SqliteReaderRepository::list_session(connection, session_id)
        .map(|items| items.into_iter().map(history_dto).collect())
        .map_err(|error| error.to_string())
}

fn history_dto(item: ReaderHistoryItem) -> ReaderHistoryDto {
    ReaderHistoryDto {
        utterance_id: item.utterance_id.to_string(),
        original_text: item.original_text,
        current_text: item.current_text,
        revision_number: item.revision_number,
        captured_at: item.captured_at.to_storage_string(),
        generation_id: item.generation_id,
        confidence: item.confidence,
        elapsed_ms: item.elapsed_ms,
        engine_name: item.engine_name,
        model_version: item.model_version,
    }
}

pub fn export_active_game_profile() -> Result<String, String> {
    let state = lock_state();
    state
        .active
        .as_ref()
        .and_then(|active| active.profile.as_ref())
        .ok_or_else(|| "当前会话还没有可导出的游戏配置档".to_owned())?
        .export_json()
        .map_err(|error| error.to_string())
}

pub fn validate_game_profile_json(json: String) -> Result<GameProfileDto, String> {
    GameProfileConfig::import_json(&json)
        .map(profile_dto)
        .map_err(|error| error.to_string())
}

fn profile_dto(profile: GameProfileConfig) -> GameProfileDto {
    GameProfileDto {
        game_title: profile.game_title,
        platform_identifier: profile.platform_identifier,
        profile_name: profile.profile_name,
        region_x: profile.region.x(),
        region_y: profile.region.y(),
        region_width: profile.region.width(),
        region_height: profile.region.height(),
        sample_step: profile.sample_step,
        mean_delta_threshold: profile.mean_delta_threshold,
        stable_for_ms: profile.stable_for_ms,
        restore_token: profile.restore_token,
    }
}

pub async fn stop_reader_capture() -> Result<(), String> {
    let (mut backend, mut active) = {
        let mut state = lock_state();
        if state.operation_in_progress {
            return Err("另一项 reader 操作仍在进行".into());
        }
        let active = state
            .active
            .take()
            .ok_or_else(|| "没有活动的捕获会话".to_owned())?;
        let backend = state
            .backend
            .take()
            .ok_or_else(|| "Linux capture backend 丢失".to_owned())?;
        state.operation_in_progress = true;
        state.state = "stopping".into();
        state.message = "正在停止捕获并释放资源".into();
        (backend, active)
    };
    let worker_result = active
        .worker
        .take()
        .map(ReaderWorker::stop)
        .transpose()
        .map_err(|error| error.to_string());
    let shortcut_result = if let Some(shortcut) = active.shortcut.take() {
        shortcut.close().await.map_err(|error| error.to_string())
    } else {
        Ok(())
    };
    let capture_result = backend.stop().await.map_err(|error| error.to_string());

    let mut state = lock_state();
    if let Some(connection) = state.connection.as_mut() {
        let _ = connection.execute(
            "UPDATE capture_sessions SET ended_at=?2 WHERE id=?1 AND ended_at IS NULL",
            params![
                active.session_id.to_string(),
                Timestamp::now().to_storage_string()
            ],
        );
    }
    state.backend = Some(backend);
    state.operation_in_progress = false;
    state.state = "idle".into();
    state.message = "学习会话已停止".into();
    worker_result?;
    shortcut_result?;
    capture_result.map(|_| ())
}

fn set_private_file_permissions(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// Restore precondition: the reader must be fully stopped (no active capture,
/// no in-flight operation), and its long-lived database connection is
/// dropped so a restored database file is reopened from disk next time.
pub(crate) fn prepare_for_restore() -> Result<(), String> {
    let mut state = lock_state();
    if state.operation_in_progress {
        return Err("reader 操作仍在进行，请稍后再试".into());
    }
    if state.active.is_some() {
        return Err("请先停止学习会话再恢复数据".into());
    }
    state.connection = None;
    Ok(())
}

fn write_private_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    use std::io::Write;

    let temporary = path.with_extension("json.tmp");
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::reader_status;

    #[test]
    fn reader_starts_idle_without_touching_portal_or_model_resources() {
        let status = reader_status();

        assert_eq!(status.state, "idle");
        assert_eq!(status.message, "准备开始学习会话");
    }
}
