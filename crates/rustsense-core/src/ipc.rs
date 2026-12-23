use serde::{Deserialize, Serialize};

use crate::capabilities::CapabilityReport;
use crate::types::{
    AudioMode, DeviceToggles, FanControlState, FanMode, PerformanceMode, PowerPlanInfo, SystemInfo,
    TelemetrySnapshot,
};

/// Named pipe used for local IPC between `rustsense-service` and `rustsense-ui`.
pub const IPC_PIPE_NAME: &str = r"\\.\pipe\rustsense_ipc_v1";

/// Versioned request envelope sent from UI/CLI clients to the background service.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", content = "payload")]
pub enum IpcRequest {
    Ping,
    GetCapabilities,
    GetTelemetry,
    GetHistory { max_samples: usize },
    GetSystemInfo,
    GetFanState,
    SetFanMode { mode: FanMode },
    SetCustomFanSpeed { fan_name: String, auto: bool, speed_pct: u8 },
    GetToggles,
    SetBacklight30s(bool),
    SetStickyKey(bool),
    SetWinKey(bool),
    SetSoundMode(AudioMode),
    SetDisplayPowerSaver(bool),
    GetPowerPlans,
    SetPowerPlan { guid: String },
    SetPerformanceMode(PerformanceMode),
    ApplyProfile { name: String },
    ListProfiles,
    SetSamplingIntervalMs { interval_ms: u64 },
    Shutdown,
}

/// Response envelope returned by `rustsense-service`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", content = "data")]
pub enum IpcResponse {
    Ok,
    Pong { version: String, uptime_secs: u64 },
    Capabilities(CapabilityReport),
    Telemetry(TelemetrySnapshot),
    History(Vec<TelemetrySnapshot>),
    SystemInfo(SystemInfo),
    FanState(FanControlState),
    Toggles(DeviceToggles),
    PowerPlans(Vec<PowerPlanInfo>),
    Profiles(Vec<String>),
    Error { message: String },
}

