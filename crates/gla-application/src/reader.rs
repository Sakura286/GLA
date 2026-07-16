use std::{
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use gla_capture::{CapturedFrame, ChangeConfig, FrameFlow, MonitorEvent, StabilityMonitor};
use gla_domain::NormalizedRegion;
use gla_ocr::{OcrEngine, OcrResult, RegionCrop, encode_region_png};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum ReaderEvent {
    CaptureClosed,
    Changed(u64),
    Stabilizing(u64),
    Recognizing(u64),
    Recognized {
        generation_id: u64,
        result: OcrResult,
        retained_crop: Option<RegionCrop>,
    },
    OcrFailed {
        generation_id: u64,
        message: String,
    },
}

impl ReaderEvent {
    fn is_priority(&self) -> bool {
        matches!(
            self,
            Self::CaptureClosed | Self::Recognized { .. } | Self::OcrFailed { .. }
        )
    }
}

#[derive(Debug, Error)]
pub enum ReaderWorkerError {
    #[error("reader worker did not produce an event before the timeout")]
    Timeout,
    #[error("reader worker event channel closed")]
    Closed,
    #[error("reader worker thread panicked")]
    Panicked,
    #[error("reader worker has not received a frame yet")]
    NoFrame,
}

pub struct ReaderWorker {
    events: Arc<EventQueue>,
    stop: Arc<AtomicBool>,
    current_generation: Arc<AtomicU64>,
    jobs: Arc<JobSlot>,
    handles: Vec<JoinHandle<()>>,
}

struct OcrJob {
    generation_id: u64,
    frame: CapturedFrame,
}

struct JobSlot {
    state: Mutex<JobState>,
    ready: Condvar,
}

#[derive(Default)]
struct JobState {
    latest_job: Option<OcrJob>,
    latest_frame: Option<CapturedFrame>,
}

impl Default for JobSlot {
    fn default() -> Self {
        Self {
            state: Mutex::new(JobState::default()),
            ready: Condvar::new(),
        }
    }
}

impl JobSlot {
    fn submit(&self, job: OcrJob) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state
            .latest_job
            .as_ref()
            .is_none_or(|pending| pending.generation_id <= job.generation_id)
        {
            state.latest_job = Some(job);
            drop(state);
            self.ready.notify_one();
        }
    }
}

struct EventQueue {
    capacity: usize,
    state: Mutex<EventQueueState>,
    ready: Condvar,
}

#[derive(Default)]
struct EventQueueState {
    pending: VecDeque<ReaderEvent>,
    closed: bool,
}

impl EventQueue {
    fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "event queue capacity must be non-zero");
        Self {
            capacity,
            state: Mutex::new(EventQueueState {
                pending: VecDeque::with_capacity(capacity),
                closed: false,
            }),
            ready: Condvar::new(),
        }
    }

    fn push(&self, event: ReaderEvent) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.closed {
            return;
        }
        if state.pending.len() == self.capacity {
            if let Some(index) = state.pending.iter().position(|event| !event.is_priority()) {
                state.pending.remove(index);
            } else if event.is_priority() {
                state.pending.pop_front();
            } else {
                return;
            }
        }
        state.pending.push_back(event);
        drop(state);
        self.ready.notify_one();
    }

    fn try_pop(&self) -> Result<Option<ReaderEvent>, ReaderWorkerError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(event) = state.pending.pop_front() {
            Ok(Some(event))
        } else if state.closed {
            Err(ReaderWorkerError::Closed)
        } else {
            Ok(None)
        }
    }

    fn pop_timeout(&self, timeout: Duration) -> Result<ReaderEvent, ReaderWorkerError> {
        let deadline = Instant::now() + timeout;
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while state.pending.is_empty() && !state.closed {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(ReaderWorkerError::Timeout);
            }
            let (next, wait) = self
                .ready
                .wait_timeout(state, remaining)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state = next;
            if wait.timed_out() && state.pending.is_empty() {
                return Err(ReaderWorkerError::Timeout);
            }
        }
        state.pending.pop_front().ok_or(ReaderWorkerError::Closed)
    }

    fn close(&self) {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .closed = true;
        self.ready.notify_all();
    }
}

impl ReaderWorker {
    pub fn start<E: OcrEngine + 'static>(
        frames: FrameFlow,
        region: NormalizedRegion,
        change_config: ChangeConfig,
        mut engine: E,
    ) -> Self {
        let events = Arc::new(EventQueue::new(16));
        let stop = Arc::new(AtomicBool::new(false));
        let current_generation = Arc::new(AtomicU64::new(0));
        let jobs = Arc::new(JobSlot::default());

        let monitor_stop = Arc::clone(&stop);
        let monitor_generation = Arc::clone(&current_generation);
        let monitor_jobs = Arc::clone(&jobs);
        let monitor_events = Arc::clone(&events);
        let monitor_handle = thread::spawn(move || {
            let started_at = Instant::now();
            let mut monitor = StabilityMonitor::new(change_config, region);
            let mut monitor_generation_id = 0;
            while !monitor_stop.load(Ordering::Acquire) {
                let Some(frame) = frames.try_pop() else {
                    if frames.is_closed() {
                        monitor_events.push(ReaderEvent::CaptureClosed);
                        break;
                    }
                    thread::sleep(Duration::from_millis(1));
                    continue;
                };
                monitor_jobs
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .latest_frame = Some(frame.clone());
                let event = match monitor.observe(&frame, started_at.elapsed()) {
                    Ok(event) => event,
                    Err(error) => {
                        monitor_events.push(ReaderEvent::OcrFailed {
                            generation_id: 0,
                            message: error.to_string(),
                        });
                        continue;
                    }
                };
                match event {
                    MonitorEvent::Changed(_) => {
                        monitor_generation_id =
                            monitor_generation.fetch_add(1, Ordering::AcqRel) + 1;
                        monitor_events.push(ReaderEvent::Changed(monitor_generation_id));
                    }
                    MonitorEvent::Stabilizing(_) => {
                        monitor_events.push(ReaderEvent::Stabilizing(monitor_generation_id));
                    }
                    MonitorEvent::Stable(_) => {
                        let generation_id = monitor_generation_id;
                        monitor_events.push(ReaderEvent::Recognizing(generation_id));
                        monitor_jobs.submit(OcrJob {
                            generation_id,
                            frame,
                        });
                    }
                    MonitorEvent::Unchanged(_) => {}
                }
            }
        });

        let ocr_stop = Arc::clone(&stop);
        let ocr_generation = Arc::clone(&current_generation);
        let ocr_jobs = Arc::clone(&jobs);
        let ocr_events = Arc::clone(&events);
        let ocr_handle = thread::spawn(move || {
            while !ocr_stop.load(Ordering::Acquire) {
                let mut slot = ocr_jobs
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                while slot.latest_job.is_none() && !ocr_stop.load(Ordering::Acquire) {
                    slot = ocr_jobs
                        .ready
                        .wait(slot)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                }
                let Some(job) = slot.latest_job.take() else {
                    continue;
                };
                drop(slot);
                let result = engine.recognize(&job.frame, region);
                if ocr_generation.load(Ordering::Acquire) != job.generation_id {
                    continue;
                }
                let event = match result {
                    Ok(result) if result.text().is_empty() => ReaderEvent::Recognized {
                        generation_id: job.generation_id,
                        result,
                        retained_crop: None,
                    },
                    Ok(result) => match encode_region_png(&job.frame, region) {
                        Ok(retained_crop) => ReaderEvent::Recognized {
                            generation_id: job.generation_id,
                            result,
                            retained_crop: Some(retained_crop),
                        },
                        Err(error) => ReaderEvent::OcrFailed {
                            generation_id: job.generation_id,
                            message: error.to_string(),
                        },
                    },
                    Err(error) => ReaderEvent::OcrFailed {
                        generation_id: job.generation_id,
                        message: error.to_string(),
                    },
                };
                ocr_events.push(event);
            }
        });
        Self {
            events,
            stop,
            current_generation,
            jobs,
            handles: vec![monitor_handle, ocr_handle],
        }
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<ReaderEvent, ReaderWorkerError> {
        self.events.pop_timeout(timeout)
    }

    pub fn try_recv(&self) -> Result<Option<ReaderEvent>, ReaderWorkerError> {
        self.events.try_pop()
    }

    pub fn request_recognition(&self) -> Result<u64, ReaderWorkerError> {
        let state = self
            .jobs
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let frame = state
            .latest_frame
            .clone()
            .ok_or(ReaderWorkerError::NoFrame)?;
        let generation_id = self.current_generation.fetch_add(1, Ordering::AcqRel) + 1;
        drop(state);
        self.jobs.submit(OcrJob {
            generation_id,
            frame,
        });
        self.events.push(ReaderEvent::Recognizing(generation_id));
        Ok(generation_id)
    }

    pub fn stop(mut self) -> Result<(), ReaderWorkerError> {
        self.shutdown()
    }

    fn shutdown(&mut self) -> Result<(), ReaderWorkerError> {
        self.stop.store(true, Ordering::Release);
        self.jobs.ready.notify_all();
        let mut panicked = false;
        for handle in self.handles.drain(..) {
            panicked |= handle.join().is_err();
        }
        self.events.close();
        if panicked {
            Err(ReaderWorkerError::Panicked)
        } else {
            Ok(())
        }
    }
}

impl Drop for ReaderWorker {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, Condvar, Mutex, mpsc},
        thread,
        time::{Duration, Instant},
    };

    use gla_capture::{CapturedFrame, ChangeConfig, FrameFlow, FrameSequence, PixelFormat};
    use gla_domain::NormalizedRegion;
    use gla_ocr::{OcrEngine, OcrError, OcrResult};

    use super::{ReaderEvent, ReaderWorker};

    struct FakeOcr;

    struct BlockingOcr {
        started: mpsc::Sender<()>,
        release: Arc<(Mutex<bool>, Condvar)>,
    }

    impl OcrEngine for FakeOcr {
        fn recognize(
            &mut self,
            _frame: &CapturedFrame,
            _region: NormalizedRegion,
        ) -> Result<OcrResult, OcrError> {
            OcrResult::new(
                "認識結果".into(),
                Some(0.8),
                Duration::from_millis(20),
                "fake".into(),
                "v1".into(),
            )
        }
    }

    impl OcrEngine for BlockingOcr {
        fn recognize(
            &mut self,
            _frame: &CapturedFrame,
            _region: NormalizedRegion,
        ) -> Result<OcrResult, OcrError> {
            self.started.send(()).unwrap();
            let (lock, condition) = &*self.release;
            let mut released = lock.lock().unwrap();
            while !*released {
                released = condition.wait(released).unwrap();
            }
            OcrResult::new(
                "stale".into(),
                Some(0.9),
                Duration::from_millis(50),
                "fake".into(),
                "v1".into(),
            )
        }
    }

    fn frame(sequence: u64, value: u8) -> CapturedFrame {
        CapturedFrame::new(
            FrameSequence::new(sequence),
            2,
            2,
            8,
            PixelFormat::Bgra8888,
            Arc::<[u8]>::from(vec![value; 16]),
        )
        .unwrap()
    }

    #[test]
    fn stable_frame_runs_ocr_and_emits_recognized_event() {
        let frames = FrameFlow::new(2).unwrap();
        let region = NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let config = ChangeConfig::new(1, 1, Duration::from_millis(10)).unwrap();
        let worker = ReaderWorker::start(frames.clone(), region, config, FakeOcr);
        frames.push(frame(1, 10)).unwrap();
        thread::sleep(Duration::from_millis(15));
        frames.push(frame(2, 10)).unwrap();

        let mut recognized = None;
        for _ in 0..5 {
            let event = worker.recv_timeout(Duration::from_millis(100)).unwrap();
            if let ReaderEvent::Recognized {
                result,
                retained_crop,
                ..
            } = event
            {
                recognized = Some((result, retained_crop));
                break;
            }
        }

        let (result, crop) = recognized.unwrap();
        assert_eq!(result.text(), "認識結果");
        let crop = crop.expect("non-empty recognized text retains its dialogue crop");
        assert_eq!((crop.width, crop.height), (2, 2));
        assert!(!crop.png_bytes.is_empty());
        worker.stop().unwrap();
    }

    #[test]
    fn frame_monitor_advances_generation_while_ocr_runs_and_discards_stale_result() {
        let frames = FrameFlow::new(2).unwrap();
        let region = NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let config = ChangeConfig::new(1, 1, Duration::from_millis(10)).unwrap();
        let (started_sender, started_receiver) = mpsc::channel();
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let engine = BlockingOcr {
            started: started_sender,
            release: Arc::clone(&release),
        };
        let worker = ReaderWorker::start(frames.clone(), region, config, engine);
        frames.push(frame(1, 10)).unwrap();
        thread::sleep(Duration::from_millis(15));
        frames.push(frame(2, 10)).unwrap();
        started_receiver
            .recv_timeout(Duration::from_millis(200))
            .unwrap();

        frames.push(frame(3, 200)).unwrap();
        let deadline = Instant::now() + Duration::from_millis(100);
        let mut events = Vec::new();
        while Instant::now() < deadline {
            if let Ok(event) = worker.recv_timeout(Duration::from_millis(5)) {
                events.push(event);
                if events.contains(&ReaderEvent::Changed(2)) {
                    break;
                }
            }
        }
        let (lock, condition) = &*release;
        *lock.lock().unwrap() = true;
        condition.notify_all();
        thread::sleep(Duration::from_millis(20));
        while let Ok(event) = worker.recv_timeout(Duration::from_millis(2)) {
            events.push(event);
        }
        worker.stop().unwrap();

        assert!(events.contains(&ReaderEvent::Changed(2)));
        assert!(!events.iter().any(|event| matches!(
            event,
            ReaderEvent::Recognized {
                generation_id: 1,
                ..
            }
        )));
    }

    #[test]
    fn manual_recognition_uses_the_latest_frame_without_waiting_for_stability() {
        let frames = FrameFlow::new(2).unwrap();
        let region = NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let config = ChangeConfig::new(1, 1, Duration::from_secs(30)).unwrap();
        let worker = ReaderWorker::start(frames.clone(), region, config, FakeOcr);
        frames.push(frame(1, 10)).unwrap();
        thread::sleep(Duration::from_millis(10));

        let requested_generation = worker.request_recognition().unwrap();
        let mut recognized_generation = None;
        for _ in 0..5 {
            let event = worker.recv_timeout(Duration::from_millis(100)).unwrap();
            if let ReaderEvent::Recognized { generation_id, .. } = event {
                recognized_generation = Some(generation_id);
                break;
            }
        }

        assert_eq!(recognized_generation, Some(requested_generation));
        worker.stop().unwrap();
    }

    #[test]
    fn closed_capture_flow_emits_an_actionable_terminal_event() {
        let frames = FrameFlow::new(2).unwrap();
        let region = NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).unwrap();
        let config = ChangeConfig::new(1, 1, Duration::from_secs(1)).unwrap();
        let worker = ReaderWorker::start(frames.clone(), region, config, FakeOcr);

        frames.close();

        assert_eq!(
            worker.recv_timeout(Duration::from_millis(100)).unwrap(),
            ReaderEvent::CaptureClosed
        );
        worker.stop().unwrap();
    }

    #[test]
    fn event_queue_is_bounded_and_keeps_the_latest_events() {
        let queue = super::EventQueue::new(2);
        queue.push(ReaderEvent::Changed(1));
        queue.push(ReaderEvent::Changed(2));
        queue.push(ReaderEvent::Changed(3));

        assert_eq!(queue.try_pop().unwrap(), Some(ReaderEvent::Changed(2)));
        assert_eq!(queue.try_pop().unwrap(), Some(ReaderEvent::Changed(3)));
    }

    #[test]
    fn event_queue_does_not_evict_failures_for_status_churn() {
        let queue = super::EventQueue::new(2);
        queue.push(ReaderEvent::OcrFailed {
            generation_id: 1,
            message: "failure".into(),
        });
        queue.push(ReaderEvent::Changed(2));
        queue.push(ReaderEvent::Stabilizing(2));

        assert!(matches!(
            queue.try_pop().unwrap(),
            Some(ReaderEvent::OcrFailed { .. })
        ));
        assert_eq!(queue.try_pop().unwrap(), Some(ReaderEvent::Stabilizing(2)));
    }
}
