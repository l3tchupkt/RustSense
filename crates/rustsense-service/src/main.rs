use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rustsense_service::engine::{spawn_metadata_hydrator, spawn_telemetry_loop, ServiceState};
use rustsense_service::run_ipc_server;
use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let mock_requested = std::env::args().any(|a| a == "--mock");
    let use_mock = cfg!(debug_assertions) && mock_requested;
    if mock_requested && !cfg!(debug_assertions) {
        tracing::warn!("Ignoring --mock flag in production release build; starting live mode");
    }
    let state = Arc::new(Mutex::new(if use_mock {
        tracing::info!("Starting RustSense Service in development mock mode");
        ServiceState::new_mock()
    } else {
        tracing::info!("Starting RustSense Service v{}", env!("CARGO_PKG_VERSION"));
        ServiceState::new_live()
    }));

    // Hydrate slow CIM hardware/battery metadata asynchronously so IPC pipe opens immediately
    spawn_metadata_hydrator(Arc::clone(&state));

    let shutdown = Arc::new(AtomicBool::new(false));
    let sampling_ms = Arc::new(AtomicU64::new(1000));

    let loop_handle = spawn_telemetry_loop(
        Arc::clone(&state),
        Arc::clone(&shutdown),
        Arc::clone(&sampling_ms),
    );

    if let Err(e) = run_ipc_server(
        Arc::clone(&state),
        Arc::clone(&shutdown),
        Arc::clone(&sampling_ms),
    ) {
        tracing::error!("IPC server error: {e}");
    }

    shutdown.store(true, Ordering::SeqCst);
    let _ = loop_handle.join();
    if let Ok(mut guard) = state.lock() {
        guard.safe_shutdown();
    }
    tracing::info!("RustSense Service exited cleanly");
}
