use serde::{Deserialize, Serialize};

use crate::capabilities::CapabilityReport;
use crate::types::{
    AudioMode, DeviceToggles, FanControlState, FanCurve, FanMode, PerformanceMode, PowerPlanInfo,
    ProfilePayload, SamplingMode, SystemInfo, TelemetryPoint, TelemetrySnapshot,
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
    GetHistory {
        max_samples: usize,
    },
    GetCompactHistory {
        max_samples: usize,
    },
    ClearHistory,
    GetSystemInfo,
    GetFanState,
    SetFanMode {
        mode: FanMode,
    },
    SetCustomFanSpeed {
        fan_name: String,
        auto: bool,
        speed_pct: u8,
    },
    GetFanCurve,
    SetFanCurve(FanCurve),
    ClearFanCurve,
    GetToggles,
    SetBacklight30s(bool),
    SetStickyKey(bool),
    SetWinKey(bool),
    SetSoundMode(AudioMode),
    SetDisplayPowerSaver(bool),
    GetPowerPlans,
    SetPowerPlan {
        guid: String,
    },
    SetPerformanceMode(PerformanceMode),
    ApplyProfile {
        name: String,
    },
    ListProfiles,
    GetProfiles,
    UpsertProfile(ProfilePayload),
    RenameProfile {
        old_name: String,
        new_name: String,
    },
    DeleteProfile {
        name: String,
    },
    RunCheckup,
    SetSamplingIntervalMs {
        interval_ms: u64,
    },
    SetSamplingMode(SamplingMode),
    Shutdown,
}

/// Response envelope returned by `rustsense-service`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", content = "data")]
pub enum IpcResponse {
    Ok,
    Pong {
        version: String,
        uptime_secs: u64,
    },
    Capabilities(CapabilityReport),
    Telemetry(TelemetrySnapshot),
    History(Vec<TelemetrySnapshot>),
    CompactHistory(Vec<TelemetryPoint>),
    SystemInfo(SystemInfo),
    FanState(FanControlState),
    FanCurve(Option<FanCurve>),
    Toggles(DeviceToggles),
    PowerPlans(Vec<PowerPlanInfo>),
    Profiles(Vec<String>),
    ProfileList {
        active: String,
        profiles: Vec<ProfilePayload>,
    },
    Checkup(Vec<CheckupEntry>),
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckupEntry {
    pub component: String,
    pub status: String,
    pub detail: String,
}
