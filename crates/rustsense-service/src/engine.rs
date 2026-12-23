use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustsense_core::{
    CapabilityReport, CheckupEntry, FanControlState, FanMode, IpcRequest, IpcResponse,
    ProfilePayload, RingBuffer, SamplingMode, SystemInfo, TelemetryPoint, TelemetrySnapshot,
};
use rustsense_fan::{FanController, FanSafetyConfig};
use rustsense_hardware::{create_live_backend, HardwareBackend, MockBackend};
use rustsense_monitor::{collect_system_info, mock_system_info, run_health_checkup};
use rustsense_power::{
    list_power_plans, query_battery_health, select_plan_for_mode, set_active_power_plan,
};
use rustsense_profiles::{ProfileStore, ScenarioProfile};
use rustsense_telemetry::{SamplingPolicy, TelemetryHistory};

/// Shared runtime state coordinated between the telemetry loop and IPC server.
pub struct ServiceState {
    pub backend: Box<dyn HardwareBackend>,
    pub fan: FanController,
    pub history: TelemetryHistory,
    pub compact_history: RingBuffer<TelemetryPoint>,
    pub latest_snapshot: Option<TelemetrySnapshot>,
    pub profiles: ProfileStore,
    pub system_info: SystemInfo,
    pub policy: SamplingPolicy,
    pub sampling_mode: SamplingMode,
    pub battery_meta: (Option<u32>, Option<u32>, Option<u32>),
    pub started_at: Instant,
    pub is_mock: bool,
}

impl ServiceState {
    /// Fast startup constructor: opens hardware backend immediately without blocking on CIM/PowerShell.
    /// Call `spawn_metadata_hydrator` to populate `system_info` and `battery_meta` asynchronously.
    pub fn new_live() -> Self {
        let mut backend = create_live_backend();
        let caps = backend.capabilities().clone();
        let system_info = SystemInfo {
            model: caps.model_name.clone(),
            ..Default::default()
        };
        let mut fan = FanController::new(FanSafetyConfig::default());
        if let Ok(existing_fan) = backend.read_fan_state() {
            fan.set_mode(existing_fan.mode);
        }
        let profiles = ProfileStore::load(&ProfileStore::default_path());
        Self {
            backend,
            fan,
            history: TelemetryHistory::new(60),
            compact_history: RingBuffer::new(3600),
            latest_snapshot: None,
            profiles,
            system_info,
            policy: SamplingPolicy::default(),
            sampling_mode: SamplingMode::Normal,
            battery_meta: (None, None, None),
            started_at: Instant::now(),
            is_mock: false,
        }
    }

    pub fn new_mock() -> Self {
        let backend = Box::new(MockBackend::new());
        Self {
            backend,
            fan: FanController::new(FanSafetyConfig::default()),
            history: TelemetryHistory::new(60),
            compact_history: RingBuffer::new(3600),
            latest_snapshot: None,
            profiles: ProfileStore::default(),
            system_info: mock_system_info(),
            policy: SamplingPolicy::default(),
            sampling_mode: SamplingMode::Normal,
            battery_meta: (Some(71425), Some(75000), Some(26)),
            started_at: Instant::now(),
            is_mock: true,
        }
    }

    pub fn capabilities(&self) -> CapabilityReport {
        self.backend.capabilities().clone()
    }

    pub fn collect_once(&mut self) -> Option<TelemetrySnapshot> {
        let mut snap = self.backend.read_telemetry().ok()?;
        if snap.battery.full_charge_capacity_mwh.is_none() {
            snap.battery.full_charge_capacity_mwh = self.battery_meta.0;
        }
        if snap.battery.design_capacity_mwh.is_none() {
            snap.battery.design_capacity_mwh = self.battery_meta.1;
        }
        if snap.battery.cycle_count.is_none() {
            snap.battery.cycle_count = self.battery_meta.2;
        }
        if let Some(updated_fan) = self.fan.tick(
            snap.cpu_temp_c,
            snap.gpu.as_ref().and_then(|g| g.temperature_c),
        ) {
            if let Err(e) = self.backend.apply_fan_state(&updated_fan) {
                tracing::warn!("Failed to apply safety fan update: {e}");
            }
        }
        self.compact_history
            .push(TelemetryPoint::from_snapshot(&snap));
        self.history.push(snap.clone());
        self.latest_snapshot = Some(snap.clone());
        Some(snap)
    }

    pub fn safe_shutdown(&mut self) {
        if self.fan.safety().restore_auto_on_exit && self.fan.state().mode != FanMode::Auto {
            tracing::info!("Restoring fan control to Auto on shutdown");
            self.fan.set_mode(FanMode::Auto);
            let _ = self.backend.apply_fan_state(self.fan.state());
        }
        if !self.is_mock {
            let _ = self.profiles.save(&ProfileStore::default_path());
        }
    }

    fn profile_payloads(&self) -> (String, Vec<ProfilePayload>) {
        let list = self
            .profiles
            .profiles
            .iter()
            .map(|p| ProfilePayload {
                name: p.name.clone(),
                description: p.description.clone(),
                performance_mode: p.performance_mode,
                fan_mode: p.fan_mode,
                cpu_fan_pct: p.cpu_fan_pct,
                gpu_fan_pct: p.gpu_fan_pct,
                audio_mode: p.audio_mode,
                display_power_saver: p.display_power_saver,
                win_key_enabled: p.win_key_enabled,
                backlight_30s: p.backlight_30s,
            })
            .collect();
        (self.profiles.active.clone(), list)
    }

    pub fn handle_request(
        &mut self,
        req: IpcRequest,
        shutdown: &AtomicBool,
        sampling_ms: &AtomicU64,
    ) -> IpcResponse {
        match req {
            IpcRequest::Ping => IpcResponse::Pong {
                version: env!("CARGO_PKG_VERSION").to_string(),
                uptime_secs: self.started_at.elapsed().as_secs(),
            },
            IpcRequest::GetCapabilities => IpcResponse::Capabilities(self.capabilities()),
            IpcRequest::GetTelemetry => match self.history.latest().cloned() {
                Some(snap) => IpcResponse::Telemetry(snap),
                None => match self.collect_once() {
                    Some(snap) => IpcResponse::Telemetry(snap),
                    None => IpcResponse::Error {
                        message: "telemetry unavailable".into(),
                    },
                },
            },
            IpcRequest::GetHistory { max_samples } => {
                IpcResponse::History(self.history.recent(max_samples.min(60)))
            }
            IpcRequest::GetCompactHistory { max_samples } => {
                let cap = max_samples.min(3600);
                let skip = self.compact_history.len().saturating_sub(cap);
                let pts: Vec<TelemetryPoint> =
                    self.compact_history.iter().skip(skip).copied().collect();
                IpcResponse::CompactHistory(pts)
            }
            IpcRequest::ClearHistory => {
                self.history.clear();
                self.compact_history.clear();
                IpcResponse::Ok
            }
            IpcRequest::GetSystemInfo => IpcResponse::SystemInfo(self.system_info.clone()),
            IpcRequest::GetFanState => {
                let mut st: FanControlState = self.fan.state().clone();
                if let Ok(hw) = self.backend.read_fan_state() {
                    st.mode = hw.mode;
                    if !hw.targets.is_empty() {
                        st.targets = hw.targets;
                    }
                }
                IpcResponse::FanState(st)
            }
            IpcRequest::SetFanMode { mode } => {
                self.fan.set_mode(mode);
                match self.backend.apply_fan_state(self.fan.state()) {
                    Ok(()) => IpcResponse::FanState(self.fan.state().clone()),
                    Err(e) => IpcResponse::Error {
                        message: e.to_string(),
                    },
                }
            }
            IpcRequest::SetCustomFanSpeed {
                fan_name,
                auto,
                speed_pct,
            } => {
                let current_temp = self.history.latest().and_then(|s| {
                    if fan_name.eq_ignore_ascii_case("GPU") {
                        s.gpu.as_ref().and_then(|g| g.temperature_c)
                    } else {
                        s.cpu_temp_c
                    }
                });
                if let Err(e) = self
                    .fan
                    .set_custom_target(&fan_name, auto, speed_pct, current_temp)
                {
                    return IpcResponse::Error {
                        message: e.to_string(),
                    };
                }
                match self.backend.apply_fan_state(self.fan.state()) {
                    Ok(()) => IpcResponse::FanState(self.fan.state().clone()),
                    Err(e) => IpcResponse::Error {
                        message: e.to_string(),
                    },
                }
            }
            IpcRequest::GetFanCurve => IpcResponse::FanCurve(self.fan.active_curve().cloned()),
            IpcRequest::SetFanCurve(curve) => {
                self.fan.set_curve(curve);
                let cpu_t = self.history.latest().and_then(|s| s.cpu_temp_c);
                let gpu_t = self
                    .history
                    .latest()
                    .and_then(|s| s.gpu.as_ref().and_then(|g| g.temperature_c));
                if let Some(updated) = self.fan.tick(cpu_t, gpu_t) {
                    if let Err(e) = self.backend.apply_fan_state(&updated) {
                        return IpcResponse::Error {
                            message: e.to_string(),
                        };
                    }
                }
                IpcResponse::FanState(self.fan.state().clone())
            }
            IpcRequest::ClearFanCurve => {
                self.fan.clear_curve();
                self.fan.set_mode(FanMode::Auto);
                match self.backend.apply_fan_state(self.fan.state()) {
                    Ok(()) => IpcResponse::FanState(self.fan.state().clone()),
                    Err(e) => IpcResponse::Error {
                        message: e.to_string(),
                    },
                }
            }
            IpcRequest::GetToggles => match self.backend.read_toggles() {
                Ok(t) => IpcResponse::Toggles(t),
                Err(e) => IpcResponse::Error {
                    message: e.to_string(),
                },
            },
            IpcRequest::SetBacklight30s(v) => unit_resp(self.backend.set_backlight_30s(v)),
            IpcRequest::SetStickyKey(v) => unit_resp(self.backend.set_sticky_key(v)),
            IpcRequest::SetWinKey(v) => unit_resp(self.backend.set_win_key(v)),
            IpcRequest::SetSoundMode(m) => unit_resp(self.backend.set_sound_mode(m)),
            IpcRequest::SetDisplayPowerSaver(v) => {
                unit_resp(self.backend.set_display_power_saver(v))
            }
            IpcRequest::GetPowerPlans => {
                if self.is_mock {
                    IpcResponse::PowerPlans(vec![
                        rustsense_core::PowerPlanInfo {
                            guid: "mock-bal".into(),
                            name: "Balanced".into(),
                            active: true,
                        },
                        rustsense_core::PowerPlanInfo {
                            guid: "mock-acer".into(),
                            name: "Acer".into(),
                            active: false,
                        },
                        rustsense_core::PowerPlanInfo {
                            guid: "mock-ult".into(),
                            name: "Ultimate Performance".into(),
                            active: false,
                        },
                    ])
                } else {
                    match list_power_plans() {
                        Ok(plans) => IpcResponse::PowerPlans(plans),
                        Err(e) => IpcResponse::Error {
                            message: e.to_string(),
                        },
                    }
                }
            }
            IpcRequest::SetPowerPlan { guid } => {
                if self.is_mock {
                    IpcResponse::Ok
                } else {
                    unit_resp(set_active_power_plan(&guid))
                }
            }
            IpcRequest::SetPerformanceMode(mode) => {
                if self.is_mock {
                    return IpcResponse::Ok;
                }
                match list_power_plans() {
                    Ok(plans) => {
                        if let Some(target) = select_plan_for_mode(&plans, mode) {
                            unit_resp(set_active_power_plan(&target.guid))
                        } else {
                            IpcResponse::Error {
                                message: "no matching Windows power plan found".into(),
                            }
                        }
                    }
                    Err(e) => IpcResponse::Error {
                        message: e.to_string(),
                    },
                }
            }
            IpcRequest::ApplyProfile { name } => match self.profiles.set_active(&name).cloned() {
                Ok(p) => {
                    let mut failures = Vec::new();
                    self.fan.set_mode(p.fan_mode);
                    if let Err(e) = self.backend.apply_fan_state(self.fan.state()) {
                        failures.push(format!("fan: {e}"));
                    }
                    if let Err(e) = self.backend.set_sound_mode(p.audio_mode) {
                        failures.push(format!("audio: {e}"));
                    }
                    if let Err(e) = self.backend.set_display_power_saver(p.display_power_saver) {
                        failures.push(format!("display: {e}"));
                    }
                    if let Err(e) = self.backend.set_win_key(p.win_key_enabled) {
                        failures.push(format!("win_key: {e}"));
                    }
                    if let Err(e) = self.backend.set_backlight_30s(p.backlight_30s) {
                        failures.push(format!("backlight: {e}"));
                    }
                    if !self.is_mock {
                        if let Ok(plans) = list_power_plans() {
                            if let Some(plan) = select_plan_for_mode(&plans, p.performance_mode) {
                                if let Err(e) = set_active_power_plan(&plan.guid) {
                                    failures.push(format!("power_plan: {e}"));
                                }
                            }
                        }
                        let _ = self.profiles.save(&ProfileStore::default_path());
                    }
                    if failures.is_empty() {
                        IpcResponse::Ok
                    } else {
                        IpcResponse::Error {
                            message: format!("Partial apply: {}", failures.join("; ")),
                        }
                    }
                }
                Err(e) => IpcResponse::Error {
                    message: e.to_string(),
                },
            },
            IpcRequest::ListProfiles => IpcResponse::Profiles(self.profiles.names()),
            IpcRequest::GetProfiles => {
                let (active, profiles) = self.profile_payloads();
                IpcResponse::ProfileList { active, profiles }
            }
            IpcRequest::UpsertProfile(p) => {
                let name = p.name.trim().to_string();
                if name.is_empty() {
                    return IpcResponse::Error {
                        message: "profile name cannot be empty".into(),
                    };
                }
                self.profiles.upsert(ScenarioProfile {
                    name,
                    description: p.description,
                    performance_mode: p.performance_mode,
                    fan_mode: p.fan_mode,
                    cpu_fan_pct: p.cpu_fan_pct.clamp(30, 100),
                    gpu_fan_pct: p.gpu_fan_pct.clamp(30, 100),
                    audio_mode: p.audio_mode,
                    display_power_saver: p.display_power_saver,
                    win_key_enabled: p.win_key_enabled,
                    backlight_30s: p.backlight_30s,
                    linked_apps: Vec::new(),
                });
                if !self.is_mock {
                    let _ = self.profiles.save(&ProfileStore::default_path());
                }
                let (active, profiles) = self.profile_payloads();
                IpcResponse::ProfileList { active, profiles }
            }
            IpcRequest::RenameProfile { old_name, new_name } => {
                match self.profiles.rename(&old_name, &new_name) {
                    Ok(()) => {
                        if !self.is_mock {
                            let _ = self.profiles.save(&ProfileStore::default_path());
                        }
                        let (active, profiles) = self.profile_payloads();
                        IpcResponse::ProfileList { active, profiles }
                    }
                    Err(e) => IpcResponse::Error {
                        message: e.to_string(),
                    },
                }
            }
            IpcRequest::DeleteProfile { name } => match self.profiles.delete(&name) {
                Ok(()) => {
                    if !self.is_mock {
                        let _ = self.profiles.save(&ProfileStore::default_path());
                    }
                    let (active, profiles) = self.profile_payloads();
                    IpcResponse::ProfileList { active, profiles }
                }
                Err(e) => IpcResponse::Error {
                    message: e.to_string(),
                },
            },
            IpcRequest::RunCheckup => {
                let health_pct = match (self.battery_meta.0, self.battery_meta.1) {
                    (Some(f), Some(d)) if d > 0 => Some((f as f32 / d as f32) * 100.0),
                    _ => None,
                };
                let items = run_health_checkup(&self.system_info, health_pct, self.battery_meta.2)
                    .into_iter()
                    .map(|i| CheckupEntry {
                        component: i.component,
                        status: i.status,
                        detail: i.detail,
                    })
                    .collect();
                IpcResponse::Checkup(items)
            }
            IpcRequest::SetSamplingIntervalMs { interval_ms } => {
                let clamped = interval_ms.clamp(250, 10_000);
                self.policy.active_interval_ms = clamped;
                sampling_ms.store(self.sampling_mode.interval_ms(clamped), Ordering::Relaxed);
                IpcResponse::Ok
            }
            IpcRequest::SetSamplingMode(mode) => {
                self.sampling_mode = mode;
                sampling_ms.store(
                    mode.interval_ms(self.policy.active_interval_ms),
                    Ordering::Relaxed,
                );
                IpcResponse::Ok
            }
            IpcRequest::Shutdown => {
                shutdown.store(true, Ordering::SeqCst);
                IpcResponse::Ok
            }
        }
    }
}

fn unit_resp(r: rustsense_core::Result<()>) -> IpcResponse {
    match r {
        Ok(()) => IpcResponse::Ok,
        Err(e) => IpcResponse::Error {
            message: e.to_string(),
        },
    }
}

/// One-shot background thread hydrating slow CIM `SystemInfo` & `BatteryHealth`
/// so the Named Pipe becomes ready in milliseconds instead of 3+ seconds.
pub fn spawn_metadata_hydrator(state: Arc<Mutex<ServiceState>>) {
    let is_mock = state.lock().map(|s| s.is_mock).unwrap_or(true);
    if is_mock {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("rustsense-meta".into())
        .spawn(move || {
            let batt_health = query_battery_health();
            let mut info = collect_system_info();
            if let Ok(mut guard) = state.lock() {
                guard.battery_meta = (
                    batt_health.full_charge_capacity_mwh,
                    batt_health.design_capacity_mwh,
                    batt_health.cycle_count,
                );
                if info.model.is_empty() {
                    info.model = guard.capabilities().model_name;
                }
                guard.system_info = info;
            }
        });
}

/// Spawns the low-overhead adaptive telemetry loop thread.
pub fn spawn_telemetry_loop(
    state: Arc<Mutex<ServiceState>>,
    shutdown: Arc<AtomicBool>,
    sampling_ms: Arc<AtomicU64>,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("rustsense-telemetry".into())
        .spawn(move || {
            while !shutdown.load(Ordering::Relaxed) {
                if let Ok(mut guard) = state.lock() {
                    let _ = guard.collect_once();
                }
                let interval = sampling_ms.load(Ordering::Relaxed).clamp(250, 10_000);
                let mut slept = 0u64;
                while slept < interval && !shutdown.load(Ordering::Relaxed) {
                    let step = (interval - slept).min(200);
                    std::thread::sleep(Duration::from_millis(step));
                    slept += step;
                }
            }
        })
        .expect("failed to spawn rustsense-telemetry thread")
}
