use gla_capture::{
    CapturedFrame, FlowError, FrameFlow, FrameSequence, GenerationTracker, PixelFormat, PushError,
    PushOutcome,
};

fn frame(sequence: u64) -> CapturedFrame {
    CapturedFrame::new(
        FrameSequence::new(sequence),
        1,
        1,
        4,
        PixelFormat::Bgra8888,
        vec![0; 4],
    )
    .unwrap()
}

#[test]
fn bounded_flow_drops_the_oldest_frame_and_closes_explicitly() {
    assert!(matches!(FrameFlow::new(0), Err(FlowError::ZeroCapacity)));
    let flow = FrameFlow::new(2).unwrap();

    assert_eq!(flow.push(frame(1)), Ok(PushOutcome::Queued));
    assert_eq!(flow.push(frame(2)), Ok(PushOutcome::Queued));
    assert_eq!(
        flow.push(frame(3)),
        Ok(PushOutcome::DroppedOldest(FrameSequence::new(1)))
    );
    assert_eq!(flow.len(), 2);
    assert_eq!(flow.try_pop().unwrap().sequence(), FrameSequence::new(2));
    assert_eq!(flow.try_pop().unwrap().sequence(), FrameSequence::new(3));

    flow.close();
    assert!(flow.is_closed());
    assert_eq!(flow.push(frame(4)), Err(PushError::Closed));
}

#[test]
fn generation_tracker_rejects_results_from_superseded_work() {
    let tracker = GenerationTracker::new();
    let first = tracker.advance();
    assert_eq!(first.get(), 1);
    assert!(tracker.accepts(first));

    let second = tracker.advance();
    assert_eq!(second.get(), 2);
    assert!(!tracker.accepts(first));
    assert!(tracker.accepts(second));
}
