use std::time::Duration;

use gla_capture::{
    CapturedFrame, ChangeConfig, FrameSequence, MonitorError, MonitorEvent, PixelFormat,
    StabilityMonitor,
};
use gla_domain::NormalizedRegion;

fn solid(sequence: u64, value: u8) -> CapturedFrame {
    let mut data = Vec::new();
    for _ in 0..4 {
        data.extend_from_slice(&[value, value, value, 255]);
    }
    CapturedFrame::new(
        FrameSequence::new(sequence),
        2,
        2,
        8,
        PixelFormat::Bgra8888,
        data,
    )
    .unwrap()
}

#[test]
fn changed_region_must_remain_stable_before_it_is_emitted_once() {
    let config = ChangeConfig::new(1, 10, Duration::from_millis(200)).unwrap();
    let region = NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).unwrap();
    let mut monitor = StabilityMonitor::new(config, region);

    let first = monitor.observe(&solid(1, 0), Duration::ZERO).unwrap();
    let generation_one = match first {
        MonitorEvent::Changed(generation) => generation,
        other => panic!("expected Changed, got {other:?}"),
    };
    assert_eq!(generation_one.get(), 1);
    assert_eq!(
        monitor.observe(&solid(2, 5), Duration::from_millis(100)),
        Ok(MonitorEvent::Stabilizing(generation_one))
    );
    assert_eq!(
        monitor.observe(&solid(3, 5), Duration::from_millis(200)),
        Ok(MonitorEvent::Stable(generation_one))
    );
    assert_eq!(
        monitor.observe(&solid(4, 5), Duration::from_millis(300)),
        Ok(MonitorEvent::Unchanged(generation_one))
    );

    let changed = monitor
        .observe(&solid(5, 255), Duration::from_millis(400))
        .unwrap();
    let generation_two = match changed {
        MonitorEvent::Changed(generation) => generation,
        other => panic!("expected Changed, got {other:?}"),
    };
    assert_eq!(generation_two.get(), 2);
}

#[test]
fn monitor_rejects_invalid_configuration_and_time_reversal() {
    assert_eq!(
        ChangeConfig::new(0, 10, Duration::from_millis(1)),
        Err(MonitorError::InvalidConfig)
    );
    let config = ChangeConfig::new(1, 10, Duration::from_millis(1)).unwrap();
    let region = NormalizedRegion::new(0.0, 0.0, 1.0, 1.0).unwrap();
    let mut monitor = StabilityMonitor::new(config, region);
    monitor
        .observe(&solid(1, 0), Duration::from_millis(2))
        .unwrap();
    assert_eq!(
        monitor.observe(&solid(2, 0), Duration::from_millis(1)),
        Err(MonitorError::NonMonotonicTime)
    );
}
