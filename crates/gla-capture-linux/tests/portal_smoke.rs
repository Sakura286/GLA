use std::time::Duration;

use gla_capture::{CaptureBackend, CaptureRequest};
use gla_capture_linux::{LinuxCaptureBackend, try_register_manual_recognize_shortcut};

#[tokio::test]
#[ignore = "opens the real ScreenCast Portal chooser"]
async fn real_portal_delivers_a_frame_and_releases_the_session() {
    let mut backend = LinuxCaptureBackend::probe().await.unwrap();
    let capabilities = backend.capabilities();
    assert!(capabilities.window_selection);
    assert!(capabilities.restore_token);
    assert!(capabilities.manual_button_fallback);
    let baseline_fd_count = fd_count();

    let started = backend.start(CaptureRequest::default()).await.unwrap();
    let restore_token = started
        .restore_token
        .clone()
        .expect("ScreenCast v5 did not return a restore token");
    wait_for_frame(&started.frames).await;

    let stopped = backend.stop().await.unwrap();
    assert!(stopped.worker_joined);
    assert!(stopped.portal_session_closed);
    assert!(started.frames.is_closed());

    let restored = backend
        .start(CaptureRequest {
            restore_token: Some(restore_token),
            ..CaptureRequest::default()
        })
        .await
        .unwrap();
    wait_for_frame(&restored.frames).await;
    let stopped = backend.stop().await.unwrap();
    assert!(stopped.worker_joined);
    assert!(stopped.portal_session_closed);
    assert!(restored.frames.is_closed());
    assert!(
        fd_count() <= baseline_fd_count + 1,
        "PipeWire or Portal file descriptor leaked"
    );
}

async fn wait_for_frame(frames: &gla_capture::FrameFlow) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let frame = loop {
        if let Some(frame) = frames.try_pop() {
            break frame;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "no frame within 10 seconds"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    assert!(frame.width() > 0);
    assert!(frame.height() > 0);
}

fn fd_count() -> usize {
    std::fs::read_dir("/proc/self/fd").unwrap().count()
}

#[tokio::test]
#[ignore = "opens the real GlobalShortcuts Portal configuration dialog"]
async fn real_global_shortcut_registers_and_delivers_activation() {
    let global = try_register_manual_recognize_shortcut(None)
        .await
        .expect("GlobalShortcuts v1 registration failed");
    assert!(
        !global.trigger_description().is_empty(),
        "Portal registered the shortcut without a trigger"
    );
    eprintln!(
        "press the configured manual-recognize shortcut now: {}",
        global.trigger_description()
    );
    tokio::time::timeout(Duration::from_secs(30), global.next_activation())
        .await
        .expect("no global shortcut activation within 30 seconds")
        .expect("GlobalShortcuts activation stream failed");
    global.close().await.unwrap();
}
