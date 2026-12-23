//! Client for the verified Acer NitroSense local TCP protocol.
//!
//! Endpoints observed on Nitro ANV15-52 (`NitroSense 5.1.392.0`):
//! - `127.0.0.1:46933` (`AcerAgentService.exe`)
//! - `127.0.0.1:46753` (`AcerSysMonitorService.exe`)
//!
//! Binary framing:
//!   `[0..4]`  ASCII magic `"ACER"`
//!   `[4..8]`  Little-endian `u32` `PacketID`
//!   `[8..]`   UTF-8 JSON payload
//!
//! Responses are streamed as balanced-brace JSON objects.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use rustsense_core::{Result, RustSenseError};
use serde_json::{json, Value};

pub const AGENT_PORT: u16 = 46933;
pub const SYSMON_PORT: u16 = 46753;

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketId {
    Initialization = 0,
    GetMonitorData = 10,
    GetUpdatedData = 20,
    GetConnectedDevice = 30,
    GetLightingEffectCapability = 40,
    SetDeviceData = 100,
}

pub struct AcerTcpClient {
    addr: SocketAddr,
    timeout: Duration,
}

impl AcerTcpClient {
    pub fn new(port: u16) -> Self {
        Self {
            addr: SocketAddr::from(([127, 0, 0, 1], port)),
            timeout: Duration::from_millis(1200),
        }
    }

    pub fn is_reachable(&self) -> bool {
        TcpStream::connect_timeout(&self.addr, Duration::from_millis(350)).is_ok()
    }

    pub fn send(&self, packet_id: PacketId, payload: &Value) -> Result<Value> {
        let mut stream = TcpStream::connect_timeout(&self.addr, self.timeout)
            .map_err(|e| RustSenseError::BackendUnavailable(format!("{}: {e}", self.addr)))?;
        stream.set_read_timeout(Some(self.timeout))?;
        stream.set_write_timeout(Some(self.timeout))?;
        stream.set_nodelay(true)?;

        let json_bytes = serde_json::to_vec(payload)?;
        let mut frame = Vec::with_capacity(8 + json_bytes.len());
        frame.extend_from_slice(b"ACER");
        frame.extend_from_slice(&(packet_id as u32).to_le_bytes());
        frame.extend_from_slice(&json_bytes);
        stream.write_all(&frame)?;
        stream.flush()?;

        let raw = read_one_json_object(&mut stream)?;
        let parsed: Value = serde_json::from_str(&raw)?;
        Ok(parsed)
    }

    pub fn init_query(&self, func: &str) -> Result<Value> {
        self.send(PacketId::Initialization, &json!({ "Function": func }))
    }

    pub fn get_monitor_data(&self) -> Result<Value> {
        self.send(PacketId::GetMonitorData, &json!({}))
    }

    pub fn get_updated_data(&self, func: &str) -> Result<Value> {
        self.send(PacketId::GetUpdatedData, &json!({ "Function": func }))
    }

    pub fn set_device_data(&self, func: &str, parameter: Value) -> Result<Value> {
        let resp = self.send(
            PacketId::SetDeviceData,
            &json!({ "Function": func, "Parameter": parameter }),
        )?;
        let code = result_code(&resp).unwrap_or(-1);
        if code != 0 {
            return Err(RustSenseError::CommandFailed {
                code,
                message: format!("SET_DEVICE_DATA {func} failed: {resp}"),
            });
        }
        Ok(resp)
    }
}

pub fn result_code(val: &Value) -> Option<i32> {
    match val.get("result") {
        Some(Value::Number(n)) => n.as_i64().map(|x| x as i32),
        Some(Value::String(s)) => s.parse::<i32>().ok(),
        _ => None,
    }
}

fn read_one_json_object(reader: &mut impl Read) -> Result<String> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut started = false;
    let mut depth: i32 = 0;
    let mut in_string = false;
    let mut escaped = false;
    let mut start_idx = 0usize;

    loop {
        let n = reader.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        for &byte in &chunk[..n] {
            let idx = buf.len();
            buf.push(byte);
            if !started {
                if byte == b'{' {
                    started = true;
                    depth = 1;
                    start_idx = idx;
                }
                continue;
            }
            if in_string {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    in_string = false;
                }
            } else {
                match byte {
                    b'"' => in_string = true,
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            let s = String::from_utf8_lossy(&buf[start_idx..=idx]).into_owned();
                            return Ok(s);
                        }
                    }
                    _ => {}
                }
            }
        }
        if buf.len() > 262_144 {
            return Err(RustSenseError::Protocol(
                "response exceeded 256 KiB limit".into(),
            ));
        }
    }
    Err(RustSenseError::Protocol(
        "unexpected EOF before complete JSON object".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_balanced_json_object_with_strings() {
        let sample = br#"{"request":"VERSION","data":"1.2.{3}","result":"0"}{"next":1}"#;
        let mut cur = Cursor::new(&sample[..]);
        let obj = read_one_json_object(&mut cur).unwrap();
        let v: Value = serde_json::from_str(&obj).unwrap();
        assert_eq!(result_code(&v), Some(0));
        assert_eq!(v["data"], "1.2.{3}");
    }
}
