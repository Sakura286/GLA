use std::{future::Future, pin::Pin};

use thiserror::Error;

use crate::{FlowError, FrameFlow};

pub type CaptureFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, CaptureError>> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureCapabilities {
    pub window_selection: bool,
    pub restore_token: bool,
    pub global_shortcut: bool,
    pub manual_button_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRequest {
    pub restore_token: Option<String>,
    pub frame_queue_capacity: usize,
}

impl Default for CaptureRequest {
    fn default() -> Self {
        Self {
            restore_token: None,
            frame_queue_capacity: 2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CaptureStarted {
    pub pipewire_node_id: u32,
    pub logical_size: Option<(u32, u32)>,
    pub restore_token: Option<String>,
    pub frames: FrameFlow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureStop {
    pub worker_joined: bool,
    pub portal_session_closed: bool,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CaptureError {
    #[error("capture session is already active")]
    AlreadyActive,
    #[error("capture session is not active")]
    NotActive,
    #[error(transparent)]
    InvalidFlow(#[from] FlowError),
    #[error("capture platform error: {0}")]
    Platform(String),
}

pub trait CaptureBackend: Send {
    fn capabilities(&self) -> CaptureCapabilities;
    fn start(&mut self, request: CaptureRequest) -> CaptureFuture<'_, CaptureStarted>;
    fn stop(&mut self) -> CaptureFuture<'_, CaptureStop>;
}
