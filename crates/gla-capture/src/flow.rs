use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};

use thiserror::Error;

use crate::{CapturedFrame, FrameSequence};

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum FlowError {
    #[error("frame flow capacity must be non-zero")]
    ZeroCapacity,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum PushError {
    #[error("frame flow is closed")]
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    Queued,
    DroppedOldest(FrameSequence),
}

#[derive(Debug)]
struct FlowState {
    queue: VecDeque<CapturedFrame>,
    closed: bool,
}

#[derive(Debug)]
struct FlowInner {
    capacity: usize,
    state: Mutex<FlowState>,
}

#[derive(Debug, Clone)]
pub struct FrameFlow(Arc<FlowInner>);

impl FrameFlow {
    pub fn new(capacity: usize) -> Result<Self, FlowError> {
        if capacity == 0 {
            Err(FlowError::ZeroCapacity)
        } else {
            Ok(Self(Arc::new(FlowInner {
                capacity,
                state: Mutex::new(FlowState {
                    queue: VecDeque::with_capacity(capacity),
                    closed: false,
                }),
            })))
        }
    }

    pub fn push(&self, frame: CapturedFrame) -> Result<PushOutcome, PushError> {
        let mut state = self.state();
        if state.closed {
            return Err(PushError::Closed);
        }
        let outcome = if state.queue.len() == self.0.capacity {
            let dropped = state.queue.pop_front().expect("full queue has a frame");
            PushOutcome::DroppedOldest(dropped.sequence())
        } else {
            PushOutcome::Queued
        };
        state.queue.push_back(frame);
        Ok(outcome)
    }

    pub fn try_pop(&self) -> Option<CapturedFrame> {
        self.state().queue.pop_front()
    }

    pub fn close(&self) {
        self.state().closed = true;
    }

    pub fn is_closed(&self) -> bool {
        self.state().closed
    }

    pub fn len(&self) -> usize {
        self.state().queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn state(&self) -> MutexGuard<'_, FlowState> {
        self.0
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenerationId(u64);

impl GenerationId {
    pub(crate) const fn from_raw(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Default)]
pub struct GenerationTracker(AtomicU64);

impl GenerationTracker {
    pub const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    pub fn advance(&self) -> GenerationId {
        GenerationId(self.0.fetch_add(1, Ordering::AcqRel).wrapping_add(1))
    }

    pub fn current(&self) -> GenerationId {
        GenerationId(self.0.load(Ordering::Acquire))
    }

    pub fn accepts(&self, generation: GenerationId) -> bool {
        generation == self.current()
    }
}
