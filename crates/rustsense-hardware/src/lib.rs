pub mod acer_backend;
pub mod acer_protocol;
pub mod backend;
pub mod mock_backend;
pub mod nvidia;
pub mod win32;

pub use acer_backend::AcerServiceBackend;
pub use backend::HardwareBackend;
pub use mock_backend::MockBackend;

/// Selects the best live hardware backend available on this machine.
///
/// Order of preference:
/// 1. `AcerServiceBackend` (verified live on Nitro ANV15-52 via 127.0.0.1:46933/46753 + NVML/nvidia-smi + Win32)
/// 2. `NativeWindowsBackend` (Win32 + NVML/nvidia-smi only, when Acer services are stopped/removed)
pub fn create_live_backend() -> Box<dyn HardwareBackend> {
    match AcerServiceBackend::connect() {
        Ok(backend) => {
            tracing::info!(
                "Connected to AcerServiceBackend ({})",
                backend.capabilities().model_name
            );
            Box::new(backend)
        }
        Err(err) => {
            tracing::warn!(
                "Acer services unavailable ({err}); falling back to native Windows backend"
            );
            Box::new(acer_backend::NativeWindowsBackend::new())
        }
    }
}

/// Helper to spawn background helper commands on Windows without flashing a console window.
#[cfg(windows)]
pub fn command_no_window(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[cfg(not(windows))]
pub fn command_no_window(program: &str) -> std::process::Command {
    std::process::Command::new(program)
}
