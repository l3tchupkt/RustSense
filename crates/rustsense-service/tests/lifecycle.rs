use std::sync::atomic::{AtomicBool, AtomicU64};

use rustsense_core::{AudioMode, FanMode, IpcRequest, IpcResponse};
use rustsense_service::ServiceState;

#[test]
fn mock_service_lifecycle_and_safety() {
    let mut state = ServiceState::new_mock();
    let shutdown = AtomicBool::new(false);
    let sampling = AtomicU64::new(1000);

    // Ping
    match state.handle_request(IpcRequest::Ping, &shutdown, &sampling) {
        IpcResponse::Pong { version, .. } => assert!(!version.is_empty()),
        other => panic!("unexpected response: {other:?}"),
    }

    // Capabilities mark unsupported features honestly
    match state.handle_request(IpcRequest::GetCapabilities, &shutdown, &sampling) {
        IpcResponse::Capabilities(caps) => {
            assert_eq!(
                caps.gpu_overclocking,
                rustsense_core::FeatureStatus::Unsupported
            );
            assert_eq!(
                caps.lcd_overdrive,
                rustsense_core::FeatureStatus::Unsupported
            );
        }
        other => panic!("unexpected response: {other:?}"),
    }

    // Telemetry populates bounded history
    let _ = state.collect_once().expect("mock telemetry should succeed");
    match state.handle_request(
        IpcRequest::GetHistory { max_samples: 10 },
        &shutdown,
        &sampling,
    ) {
        IpcResponse::History(hist) => assert_eq!(hist.len(), 1),
        other => panic!("unexpected response: {other:?}"),
    }

    // Fan control round-trip and safety clamping
    match state.handle_request(
        IpcRequest::SetCustomFanSpeed {
            fan_name: "CPU".into(),
            auto: false,
            speed_pct: 5,
        },
        &shutdown,
        &sampling,
    ) {
        IpcResponse::FanState(fs) => {
            assert_eq!(fs.mode, FanMode::Custom);
            let cpu = fs.targets.iter().find(|t| t.fan_name == "CPU").unwrap();
            assert!(cpu.speed_pct >= 30, "safety floor must clamp 5% -> >=30%");
        }
        other => panic!("unexpected response: {other:?}"),
    }

    // Audio mode toggle
    assert!(matches!(
        state.handle_request(
            IpcRequest::SetSoundMode(AudioMode::Shooter),
            &shutdown,
            &sampling
        ),
        IpcResponse::Ok
    ));

    // Safe shutdown restores Auto fan mode
    state.safe_shutdown();
    assert_eq!(state.fan.state().mode, FanMode::Auto);

    // Shutdown IPC flag
    let _ = state.handle_request(IpcRequest::Shutdown, &shutdown, &sampling);
    assert!(shutdown.load(std::sync::atomic::Ordering::SeqCst));
}
