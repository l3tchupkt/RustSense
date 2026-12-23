use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustsense_core::{
    CapabilityReport, FanControlState, FanMode, IpcRequest, IpcResponse, SystemInfo,
    TelemetrySnapshot,
};
use rustsense_fan::{FanController, FanSafetyConfig};
use rustsense_hardware::{create_live_backend, HardwareBackend, MockBackend};
use rustsense_monitor::{collect_system_info, mock_system_info};
use rustsense_power::{
    list_power_plans, query_battery_health, select_plan_for_mode, set_active_power_plan,
};
use rustsense_profiles::ProfileStore;
use rustsense_telemetry::{SamplingPolicy, TelemetryHistory};

/// Shared runtime state coordinated between the telemetry loop and IPC server.
pub struct ServiceState {
    pub backend: Box<dyn HardwareBackend>,
    pub fan: FanController,
    pub history: TelemetryHistory,
    pub profiles: ProfileStore,
    pub system_info: SystemInfo,
    pub policy: SamplingPolicy,
    pub battery_meta: (Option<u32>, Option<u32>, Option<u32>),
    pub started_at: Instant,
    pub is_mock: bool,
}

impl ServiceState {
    pub fn new_live() -> Self {
        let mut backend = create_live_backend();
        let batt_health = query_battery_health();
        let battery_meta = (
            batt_health.full_charge_capacity_mwh,
            batt_health.design_capacity_mwh,
            batt_health.cycle_count,
        );
        let caps = backend.capabilities().clone();
        let mut system_info = collect_system_info();
        if system_info.model.is_empty() {
            system_info.model = caps.model_name;
        }
        let mut fan = FanController::new(FanSafetyConfig::default());
        if let Ok(existing_fan) = backend.read_fan_state() {
            fan.set_mode(existing_fan.mode);
        }
        let profiles = ProfileStore::load(&ProfileStore::default_path());
        Self {
            backend,
            fan,
            history: TelemetryHistory::new(300),
            profiles,
            system_info,
            policy: SamplingPolicy::default(),
            battery_meta,
            started_at: Instant::now(),
            is_mock: false,
        }
    }

    pub fn new_mock() -> Self {
        let backend = Box::new(MockBackend::new());
        Self {
            backend,
            fan: FanController::new(FanSafetyConfig::default()),
            history: TelemetryHistory::new(300),
            profiles: ProfileStore::default(),
            system_info: mock_system_info(),
            policy: SamplingPolicy::default(),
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
        if let Some(updated_fan) = self
            .fan
            .tick(snap.cpu_temp_c, snap.gpu.as_ref().and_then(|g| g.temperature_c))
        {
            if let Err(e) = self.backend.apply_fan_state(&updated_fan) {
                tracing::warn!("Failed to apply safety fan update: {e}");
            }
        }
        self.history.push(snap.clone());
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
                IpcResponse::History(self.history.recent(max_samples.min(1000)))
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
            IpcRequest::GetPowerPlans => match list_power_plans() {
                Ok(plans) => IpcResponse::PowerPlans(plans),
                Err(e) => IpcResponse::Error {
                    message: e.to_string(),
                },
            },
            IpcRequest::SetPowerPlan { guid } => unit_resp(set_active_power_plan(&guid)),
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
                    self.fan.set_mode(p.fan_mode);
                    let _ = self.backend.apply_fan_state(self.fan.state());
                    let _ = self.backend.set_sound_mode(p.audio_mode);
                    let _ = self.backend.set_display_power_saver(p.display_power_saver);
                    let _ = self.backend.set_win_key(p.win_key_enabled);
                    let _ = self.backend.set_backlight_30s(p.backlight_30s);
                    if !self.is_mock {
                        if let Ok(plans) = list_power_plans() {
                            if let Some(plan) = select_plan_for_mode(&plans, p.performance_mode) {
                                let _ = set_active_power_plan(&plan.guid);
                            }
                        }
                        let _ = self.profiles.save(&ProfileStore::default_path());
                    }
                    IpcResponse::Ok
                }
                Err(e) => IpcResponse::Error {
                    message: e.to_string(),
                },
            },
            IpcRequest::ListProfiles => IpcResponse::Profiles(self.profiles.names()),
            IpcRequest::SetSamplingIntervalMs { interval_ms } => {
                let clamped = interval_ms.clamp(250, 10_000);
                sampling_ms.store(clamped, Ordering::Relaxed);
                self.policy.active_interval_ms = clamped;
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

/// Spawns the low-overhead adaptive telemetry loop thread.
pub fn spawn_telemetry_loop(
    state: Arc<Mutex<ServiceState>>,
    shutdown: Arc<AtomicBool>,
    sampling_ms: Arc<AtomicU64>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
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
}

