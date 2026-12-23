use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rustsense_core::{IpcRequest, IpcResponse, IPC_PIPE_NAME};

use crate::engine::ServiceState;

#[cfg(windows)]
pub fn run_ipc_server(
    state: Arc<Mutex<ServiceState>>,
    shutdown: Arc<AtomicBool>,
    sampling_ms: Arc<AtomicU64>,
) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_MESSAGE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT,
    };

    let pipe_w: Vec<u16> = IPC_PIPE_NAME.encode_utf16().chain(Some(0)).collect();
    tracing::info!("RustSense IPC server listening on {IPC_PIPE_NAME}");

    while !shutdown.load(Ordering::Relaxed) {
        // SAFETY: Valid null-terminated UTF-16 pipe name; remote clients rejected.
        let handle = unsafe {
            CreateNamedPipeW(
                pipe_w.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                16,
                65536,
                65536,
                500,
                std::ptr::null(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            tracing::error!(
                "CreateNamedPipeW failed: {}",
                std::io::Error::last_os_error()
            );
            std::thread::sleep(std::time::Duration::from_millis(500));
            continue;
        }

        // SAFETY: Valid pipe handle.
        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) } != 0
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;

        if connected && !shutdown.load(Ordering::Relaxed) {
            let mut buf = vec![0u8; 65536];
            let mut read: u32 = 0;
            // SAFETY: Valid handle and mutable buffer.
            let ok = unsafe {
                ReadFile(
                    handle,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut read,
                    std::ptr::null_mut(),
                )
            } != 0;

            if ok && read > 0 {
                let response = match serde_json::from_slice::<IpcRequest>(&buf[..read as usize]) {
                    Ok(req) => match state.lock() {
                        Ok(mut guard) => guard.handle_request(req, &shutdown, &sampling_ms),
                        Err(_) => IpcResponse::Error {
                            message: "service state lock poisoned".into(),
                        },
                    },
                    Err(e) => IpcResponse::Error {
                        message: format!("invalid IPC request: {e}"),
                    },
                };
                if let Ok(bytes) = serde_json::to_vec(&response) {
                    let mut written: u32 = 0;
                    // SAFETY: Valid handle and immutable response bytes.
                    unsafe {
                        let _ = WriteFile(
                            handle,
                            bytes.as_ptr(),
                            bytes.len() as u32,
                            &mut written,
                            std::ptr::null_mut(),
                        );
                        let _ = FlushFileBuffers(handle);
                    }
                }
            }
        }

        // SAFETY: Valid pipe handle owned by this iteration.
        unsafe {
            let _ = DisconnectNamedPipe(handle);
            let _ = CloseHandle(handle);
        }
    }

    tracing::info!("RustSense IPC server stopped cleanly");
    Ok(())
}

#[cfg(not(windows))]
pub fn run_ipc_server(
    _state: Arc<Mutex<ServiceState>>,
    shutdown: Arc<AtomicBool>,
    _sampling_ms: Arc<AtomicU64>,
) -> std::io::Result<()> {
    while !shutdown.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Ok(())
}
