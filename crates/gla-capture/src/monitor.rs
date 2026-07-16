use std::time::Duration;

use gla_domain::NormalizedRegion;
use thiserror::Error;

use crate::{CapturedFrame, GenerationId, PixelRegion};

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum MonitorError {
    #[error("sample step and stability duration must be non-zero")]
    InvalidConfig,
    #[error("observation timestamps must be monotonic")]
    NonMonotonicTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeConfig {
    sample_step: u32,
    mean_delta_threshold: u8,
    stable_for: Duration,
}

impl ChangeConfig {
    pub fn new(
        sample_step: u32,
        mean_delta_threshold: u8,
        stable_for: Duration,
    ) -> Result<Self, MonitorError> {
        if sample_step == 0 || stable_for.is_zero() {
            return Err(MonitorError::InvalidConfig);
        }
        Ok(Self {
            sample_step,
            mean_delta_threshold,
            stable_for,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorEvent {
    Changed(GenerationId),
    Stabilizing(GenerationId),
    Stable(GenerationId),
    Unchanged(GenerationId),
}

#[derive(Debug)]
pub struct StabilityMonitor {
    config: ChangeConfig,
    region: NormalizedRegion,
    signature: Option<Vec<u8>>,
    last_observed_at: Option<Duration>,
    changed_at: Duration,
    generation: u64,
    stable_emitted: bool,
}

impl StabilityMonitor {
    pub fn new(config: ChangeConfig, region: NormalizedRegion) -> Self {
        Self {
            config,
            region,
            signature: None,
            last_observed_at: None,
            changed_at: Duration::ZERO,
            generation: 0,
            stable_emitted: false,
        }
    }

    pub fn observe(
        &mut self,
        frame: &CapturedFrame,
        observed_at: Duration,
    ) -> Result<MonitorEvent, MonitorError> {
        if self
            .last_observed_at
            .is_some_and(|previous| observed_at < previous)
        {
            return Err(MonitorError::NonMonotonicTime);
        }
        self.last_observed_at = Some(observed_at);

        let signature = self.signature(frame);
        let changed = self
            .signature
            .as_deref()
            .is_none_or(|previous| self.mean_delta_exceeds(previous, &signature));
        self.signature = Some(signature);

        if changed {
            self.generation = self.generation.wrapping_add(1);
            if self.generation == 0 {
                self.generation = 1;
            }
            self.changed_at = observed_at;
            self.stable_emitted = false;
            return Ok(MonitorEvent::Changed(self.current_generation()));
        }
        if !self.stable_emitted
            && observed_at.saturating_sub(self.changed_at) >= self.config.stable_for
        {
            self.stable_emitted = true;
            return Ok(MonitorEvent::Stable(self.current_generation()));
        }
        if self.stable_emitted {
            Ok(MonitorEvent::Unchanged(self.current_generation()))
        } else {
            Ok(MonitorEvent::Stabilizing(self.current_generation()))
        }
    }

    fn current_generation(&self) -> GenerationId {
        GenerationId::from_raw(self.generation)
    }

    fn signature(&self, frame: &CapturedFrame) -> Vec<u8> {
        let region = PixelRegion::from_normalized(self.region, frame.width(), frame.height());
        let mut values = Vec::new();
        let step = self.config.sample_step as usize;
        for y in (region.y()..region.y() + region.height()).step_by(step) {
            for x in (region.x()..region.x() + region.width()).step_by(step) {
                if let Some(luma) = frame.luma_at(x, y) {
                    values.push(luma);
                }
            }
        }
        values
    }

    fn mean_delta_exceeds(&self, previous: &[u8], current: &[u8]) -> bool {
        if previous.len() != current.len() || previous.is_empty() {
            return true;
        }
        let total_delta: u64 = previous
            .iter()
            .zip(current)
            .map(|(left, right)| u64::from(left.abs_diff(*right)))
            .sum();
        total_delta > u64::from(self.config.mean_delta_threshold) * previous.len() as u64
    }
}
