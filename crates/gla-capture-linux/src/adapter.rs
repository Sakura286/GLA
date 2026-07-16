use ashpd::desktop::{
    PersistMode, Session,
    screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType},
};
use gla_capture::{
    CaptureBackend, CaptureCapabilities, CaptureError, CaptureFuture, CaptureRequest,
    CaptureStarted, CaptureStop, FrameFlow,
};

use crate::worker::PipeWireWorker;

struct ActiveCapture {
    session: Session<Screencast>,
    worker: PipeWireWorker,
    frames: FrameFlow,
}

pub struct LinuxCaptureBackend {
    capabilities: CaptureCapabilities,
    active: Option<ActiveCapture>,
}

impl LinuxCaptureBackend {
    pub async fn probe() -> Result<Self, CaptureError> {
        let screencast = Screencast::new().await.map_err(platform_error)?;
        let source_types = screencast
            .available_source_types()
            .await
            .map_err(platform_error)?;
        let shortcut_version = ashpd::desktop::global_shortcuts::GlobalShortcuts::new()
            .await
            .ok()
            .map(|proxy| proxy.version());
        Ok(Self {
            capabilities: CaptureCapabilities {
                window_selection: source_types.contains(SourceType::Window),
                restore_token: screencast.version() >= 4,
                global_shortcut: shortcut_version.is_some_and(|version| version >= 1),
                manual_button_fallback: true,
            },
            active: None,
        })
    }

    async fn start_inner(
        &mut self,
        request: CaptureRequest,
    ) -> Result<CaptureStarted, CaptureError> {
        if self.active.is_some() {
            return Err(CaptureError::AlreadyActive);
        }
        if !self.capabilities.window_selection {
            return Err(CaptureError::Platform(
                "ScreenCast Portal does not advertise window selection".to_owned(),
            ));
        }
        let frames = FrameFlow::new(request.frame_queue_capacity)?;
        let proxy = Screencast::new().await.map_err(platform_error)?;
        let session = proxy
            .create_session(Default::default())
            .await
            .map_err(platform_error)?;

        let opened = Self::open_portal_stream(
            &proxy,
            &session,
            request.restore_token.as_deref(),
            self.capabilities.restore_token,
        )
        .await;
        let (stream, restore_token, remote_fd) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                let _ = session.close().await;
                return Err(error);
            }
        };
        let node_id = stream.pipe_wire_node_id();
        let logical_size = stream.size().and_then(|(width, height)| {
            Some((u32::try_from(width).ok()?, u32::try_from(height).ok()?))
        });
        let worker = match PipeWireWorker::start(node_id, remote_fd, frames.clone()) {
            Ok(worker) => worker,
            Err(error) => {
                frames.close();
                let _ = session.close().await;
                return Err(CaptureError::Platform(error.to_string()));
            }
        };
        self.active = Some(ActiveCapture {
            session,
            worker,
            frames: frames.clone(),
        });
        Ok(CaptureStarted {
            pipewire_node_id: node_id,
            logical_size,
            restore_token,
            frames,
        })
    }

    async fn open_portal_stream(
        proxy: &Screencast,
        session: &Session<Screencast>,
        restore_token: Option<&str>,
        supports_restore: bool,
    ) -> Result<
        (
            ashpd::desktop::screencast::Stream,
            Option<String>,
            std::os::fd::OwnedFd,
        ),
        CaptureError,
    > {
        let mut options = SelectSourcesOptions::default()
            .set_cursor_mode(CursorMode::Hidden)
            .set_sources(Some(SourceType::Window.into()))
            .set_multiple(false);
        if supports_restore {
            options = options
                .set_persist_mode(PersistMode::ExplicitlyRevoked)
                .set_restore_token(restore_token);
        }
        proxy
            .select_sources(session, options)
            .await
            .map_err(platform_error)?
            .response()
            .map_err(platform_error)?;
        let response = proxy
            .start(session, None, Default::default())
            .await
            .map_err(platform_error)?
            .response()
            .map_err(platform_error)?;
        let stream = response.streams().first().cloned().ok_or_else(|| {
            CaptureError::Platform("ScreenCast Portal returned no selected stream".to_owned())
        })?;
        let restore_token = response.restore_token().map(ToOwned::to_owned);
        let remote_fd = proxy
            .open_pipe_wire_remote(session, Default::default())
            .await
            .map_err(platform_error)?;
        Ok((stream, restore_token, remote_fd))
    }

    async fn stop_inner(&mut self) -> Result<CaptureStop, CaptureError> {
        let Some(mut active) = self.active.take() else {
            return Err(CaptureError::NotActive);
        };
        active.frames.close();
        let worker_result = active.worker.stop();
        let portal_result = active.session.close().await;
        if let Err(error) = worker_result {
            return Err(CaptureError::Platform(error.to_string()));
        }
        portal_result.map_err(platform_error)?;
        Ok(CaptureStop {
            worker_joined: true,
            portal_session_closed: true,
        })
    }
}

impl CaptureBackend for LinuxCaptureBackend {
    fn capabilities(&self) -> CaptureCapabilities {
        self.capabilities
    }

    fn start(&mut self, request: CaptureRequest) -> CaptureFuture<'_, CaptureStarted> {
        Box::pin(self.start_inner(request))
    }

    fn stop(&mut self) -> CaptureFuture<'_, CaptureStop> {
        Box::pin(self.stop_inner())
    }
}

fn platform_error(error: impl std::fmt::Display) -> CaptureError {
    CaptureError::Platform(error.to_string())
}
