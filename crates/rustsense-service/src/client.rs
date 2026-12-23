use std::io::{Read, Write};

use rustsense_core::{IpcRequest, IpcResponse, Result, RustSenseError, IPC_PIPE_NAME};

/// Lightweight synchronous client for `rustsense-service`'s local named pipe.
pub struct IpcClient {
    pipe_name: String,
}

impl Default for IpcClient {
    fn default() -> Self {
        Self::new(IPC_PIPE_NAME)
    }
}

impl IpcClient {
    pub fn new(pipe_name: impl Into<String>) -> Self {
        Self {
            pipe_name: pipe_name.into(),
        }
    }

    pub fn send(&self, req: &IpcRequest) -> Result<IpcResponse> {
        let mut last_err = None;
        let mut file_opt = None;
        for _ in 0..5 {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.pipe_name)
            {
                Ok(f) => {
                    file_opt = Some(f);
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            }
        }
        let mut file = file_opt.ok_or_else(|| {
            RustSenseError::BackendUnavailable(format!(
                "service pipe offline: {}",
                last_err.map(|e| e.to_string()).unwrap_or_default()
            ))
        })?;
        let payload = serde_json::to_vec(req)?;
        file.write_all(&payload)?;
        file.flush()?;

        let mut buf = vec![0u8; 65536];
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Err(RustSenseError::Protocol("empty IPC response".into()));
        }
        let resp: IpcResponse = serde_json::from_slice(&buf[..n])?;
        Ok(resp)
    }

    pub fn ping(&self) -> bool {
        matches!(self.send(&IpcRequest::Ping), Ok(IpcResponse::Pong { .. }))
    }
}

