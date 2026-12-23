use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustsense_core::{
    AudioMode, CapabilityReport, DeviceToggles, FanControlState, FanMode, PerformanceMode,
    PowerPlanInfo, SystemInfo, TelemetrySnapshot,
};
use rustsense_fan::{FanController, FanSafetyConfig};
use rustsense_hardware::{create_live_backend, HardwareBackend, MockBackend};
use rustsense_monitor::{collect_system_info, mock_system_info};
use rustsense_power::{
    list_power_plans, query_battery_health, select_plan_for_mode, set_active_power_plan,
};
use rustsense_profiles::ProfileStore;
use rustsense_telemetry::TelemetryHistory;

pub enum WorkerCommand {
    SetFanMode(FanMode),
    SetCustomFan { fan_name: String, auto: bool, speed_pct: u8 },
    SetBacklight30s(bool),
    SetStickyKey(bool),
    SetWinKey(bool),
    SetSoundMode(AudioMode),
    SetDisplayPowerSaver(bool),
    SetPowerPlan(String),
    SetPerformanceMode(PerformanceMode),
    ApplyProfile(String),
    RefreshPlans,
}

#[derive(Clone)]
pub struct SharedState {
    pub capabilities: CapabilityReport,
    pub latest: Option<TelemetrySnapshot>,
    pub history: Vec<TelemetrySnapshot>,
    pub fan_state: FanControlState,
    pub toggles: DeviceToggles,
    pub system_info: SystemInfo,
    pub power_plans: Vec<PowerPlanInfo>,
    pub profiles: ProfileStore,
    pub battery_full_mwh: Option<u32>,
    pub battery_design_mwh: Option<u32>,
    pub battery_cycles: Option<u32>,
    pub last_status: String,
    pub last_error: Option<String>,
    pub is_mock: bool,
}

pub struct BackendWorker {
    pub shared: Arc<Mutex<SharedState>>,
    pub tx: Sender<WorkerCommand>,
    pub sampling_ms: Arc<AtomicU64>,
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl BackendWorker {
    pub fn spawn(use_mock: bool) -> Self {
        let (tx, rx): (Sender<WorkerCommand>, Receiver<WorkerCommand>) = mpsc::channel();
        let shutdown = Arc::new(AtomicBool::new(false));
        let sampling_ms = Arc::new(AtomicU64::new(1000));

        let initial_state = SharedState {
            capabilities: CapabilityReport::default(),
            latest: None,
            history: Vec::new(),
            fan_state: FanControlState::default(),
            toggles: DeviceToggles::default(),
            system_info: if use_mock {
                mock_system_info()
            } else {
                SystemInfo::default()
            },
            power_plans: Vec::new(),
            profiles: if use_mock {
                ProfileStore::default()
            } else {
                ProfileStore::load(&ProfileStore::default_path())
            },
            battery_full_mwh: None,
            battery_design_mwh: None,
            battery_cycles: None,
            last_status: "Initializing hardware backend...".to_string(),
            last_error: None,
            is_mock: use_mock,
        };
        let shared = Arc::new(Mutex::new(initial_state));

        let shared_bg = Arc::clone(&shared);
        let shutdown_bg = Arc::clone(&shutdown);
        let sampling_bg = Arc::clone(&sampling_ms);

        let handle = std::thread::Builder::new()
            .name("rustsense-worker".into())
            .spawn(move || {
                let mut backend: Box<dyn HardwareBackend> = if use_mock {
                    Box::new(MockBackend::new())
                } else {
                    create_live_backend()
                };
                let mut fan = FanController::new(FanSafetyConfig::default());
                let mut history = TelemetryHistory::new(300);

                let caps = backend.capabilities().clone();
                let toggles = backend.read_toggles().unwrap_or_default();
                let fan_state = backend.read_fan_state().unwrap_or_default();
                fan.set_mode(fan_state.mode);
                let plans = if use_mock {
                    vec![
                        PowerPlanInfo { guid: "mock-bal".into(), name: "Balanced".into(), active: true },
                        PowerPlanInfo { guid: "mock-acer".into(), name: "Acer".into(), active: false },
                        PowerPlanInfo { guid: "mock-ult".into(), name: "Ultimate Performance".into(), active: false },
                    ]
                } else {
                    list_power_plans().unwrap_or_default()
                };
                let sys_info = if use_mock {
                    mock_system_info()
                } else {
                    collect_system_info()
                };
                let batt_meta = if use_mock {
                    (Some(71425), Some(75000), Some(26))
                } else {
                    let b = query_battery_health();
                    (b.full_charge_capacity_mwh, b.design_capacity_mwh, b.cycle_count)
                };

                if let Ok(mut st) = shared_bg.lock() {
                    st.capabilities = caps;
                    st.toggles = toggles;
                    st.fan_state = fan_state;
                    st.power_plans = plans;
                    st.system_info = sys_info;
                    st.battery_full_mwh = batt_meta.0;
                    st.battery_design_mwh = batt_meta.1;
                    st.battery_cycles = batt_meta.2;
                    st.last_status = "Ready".to_string();
                }

                let mut last_toggle_sync = std::time::Instant::now();
                while !shutdown_bg.load(Ordering::Relaxed) {
                    // Drain queued commands immediately
                    while let Ok(cmd) = rx.try_recv() {
                        handle_command(cmd, backend.as_mut(), &mut fan, &shared_bg, use_mock);
                    }

                    // Poll telemetry once
                    if let Ok(mut snap) = backend.read_telemetry() {
                        if snap.battery.full_charge_capacity_mwh.is_none() {
                            snap.battery.full_charge_capacity_mwh = batt_meta.0;
                        }
                        if snap.battery.design_capacity_mwh.is_none() {
                            snap.battery.design_capacity_mwh = batt_meta.1;
                        }
                        if snap.battery.cycle_count.is_none() {
                            snap.battery.cycle_count = batt_meta.2;
                        }

                        if let Some(updated_fan) = fan.tick(
                            snap.cpu_temp_c,
                            snap.gpu.as_ref().and_then(|g| g.temperature_c),
                        ) {
                            let _ = backend.apply_fan_state(&updated_fan);
                        }

                        history.push(snap.clone());
                        if let Ok(mut st) = shared_bg.lock() {
                            st.latest = Some(snap);
                            st.history = history.recent(300);
                            st.fan_state.emergency_override_active =
                                fan.state().emergency_override_active;
                        }
                    }

                    if last_toggle_sync.elapsed() >= Duration::from_secs(10) {
                        if let Ok(t) = backend.read_toggles() {
                            if let Ok(mut st) = shared_bg.lock() {
                                st.toggles = t;
                            }
                        }
                        last_toggle_sync = std::time::Instant::now();
                    }

                    // Interruptible sleep — zero busy-waiting
                    let interval = sampling_bg.load(Ordering::Relaxed).clamp(250, 10_000);
                    let mut waited = 0u64;
                    while waited < interval && !shutdown_bg.load(Ordering::Relaxed) {
                        if let Ok(cmd) = rx.recv_timeout(Duration::from_millis(120)) {
                            handle_command(cmd, backend.as_mut(), &mut fan, &shared_bg, use_mock);
                        }
                        waited += 120;
                    }
                }

                // Restore fan safety on graceful exit
                if fan.safety().restore_auto_on_exit && fan.state().mode != FanMode::Auto {
                    fan.set_mode(FanMode::Auto);
                    let _ = backend.apply_fan_state(fan.state());
                }
            })
            .expect("failed to spawn rustsense-worker thread");

        Self {
            shared,
            tx,
            sampling_ms,
            shutdown,
            handle: Some(handle),
        }
    }

    pub fn send(&self, cmd: WorkerCommand) {
        let _ = self.tx.send(cmd);
    }
}

impl Drop for BackendWorker {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn handle_command(
    cmd: WorkerCommand,
    backend: &mut dyn HardwareBackend,
    fan: &mut FanController,
    shared: &Arc<Mutex<SharedState>>,
    use_mock: bool,
) {
    let mut status: Option<String> = None;
    let mut err: Option<String> = None;

    match cmd {
        WorkerCommand::SetFanMode(mode) => {
            fan.set_mode(mode);
            match backend.apply_fan_state(fan.state()) {
                Ok(()) => status = Some(format!("Fan mode set to {}", mode.label())),
                Err(e) => err = Some(e.to_string()),
            }
            if let Ok(mut st) = shared.lock() {
                st.fan_state = fan.state().clone();
            }
        }
        WorkerCommand::SetCustomFan { fan_name, auto, speed_pct } => {
            let temp = shared.lock().ok().and_then(|st| {
                st.latest.as_ref().and_then(|s| {
                    if fan_name.eq_ignore_ascii_case("GPU") {
                        s.gpu.as_ref().and_then(|g| g.temperature_c)
                    } else {
                        s.cpu_temp_c
                    }
                })
            });
            match fan.set_custom_target(&fan_name, auto, speed_pct, temp) {
                Ok(t) => match backend.apply_fan_state(fan.state()) {
                    Ok(()) => {
                        status = Some(format!(
                            "{} fan set to {}",
                            t.fan_name,
                            if t.auto {
                                "Auto".to_string()
                            } else {
                                format!("{}%", t.speed_pct)
                            }
                        ));
                    }
                    Err(e) => err = Some(e.to_string()),
                },
                Err(e) => err = Some(e.to_string()),
            }
            if let Ok(mut st) = shared.lock() {
                st.fan_state = fan.state().clone();
            }
        }
        WorkerCommand::SetBacklight30s(v) => match backend.set_backlight_30s(v) {
            Ok(()) => {
                if let Ok(mut st) = shared.lock() {
                    st.toggles.backlight_30s = Some(v);
                }
                status = Some(format!("Backlight 30s timeout: {}", if v { "ON" } else { "OFF" }));
            }
            Err(e) => err = Some(e.to_string()),
        },
        WorkerCommand::SetStickyKey(v) => match backend.set_sticky_key(v) {
            Ok(()) => {
                if let Ok(mut st) = shared.lock() {
                    st.toggles.sticky_key = Some(v);
                }
                status = Some(format!("Sticky Keys: {}", if v { "ON" } else { "OFF" }));
            }
            Err(e) => err = Some(e.to_string()),
        },
        WorkerCommand::SetWinKey(v) => match backend.set_win_key(v) {
            Ok(()) => {
                if let Ok(mut st) = shared.lock() {
                    st.toggles.win_key_enabled = Some(v);
                }
                status = Some(format!("Windows Key: {}", if v { "Enabled" } else { "Locked" }));
            }
            Err(e) => err = Some(e.to_string()),
        },
        WorkerCommand::SetSoundMode(m) => match backend.set_sound_mode(m) {
            Ok(()) => {
                if let Ok(mut st) = shared.lock() {
                    st.toggles.sound_mode = Some(m);
                }
                status = Some(format!("DTS Audio mode: {}", m.label()));
            }
            Err(e) => err = Some(e.to_string()),
        },
        WorkerCommand::SetDisplayPowerSaver(v) => match backend.set_display_power_saver(v) {
            Ok(()) => {
                if let Ok(mut st) = shared.lock() {
                    st.toggles.display_power_saver = Some(v);
                }
                status = Some(format!("Display Power Saver: {}", if v { "ON" } else { "OFF" }));
            }
            Err(e) => err = Some(e.to_string()),
        },
        WorkerCommand::SetPowerPlan(guid) => {
            if use_mock {
                if let Ok(mut st) = shared.lock() {
                    for p in &mut st.power_plans {
                        p.active = p.guid == guid;
                    }
                }
                status = Some("Power plan switched (simulated)".into());
            } else {
                match set_active_power_plan(&guid) {
                    Ok(()) => {
                        if let Ok(plans) = list_power_plans() {
                            if let Ok(mut st) = shared.lock() {
                                st.power_plans = plans;
                            }
                        }
                        status = Some("Windows power plan updated".into());
                    }
                    Err(e) => err = Some(e.to_string()),
                }
            }
        }
        WorkerCommand::SetPerformanceMode(mode) => {
            if use_mock {
                status = Some(format!("Mode set to {} (simulated)", mode.label()));
            } else if let Ok(plans) = list_power_plans() {
                if let Some(target) = select_plan_for_mode(&plans, mode) {
                    match set_active_power_plan(&target.guid) {
                        Ok(()) => {
                            let name = target.name.clone();
                            if let Ok(updated) = list_power_plans() {
                                if let Ok(mut st) = shared.lock() {
                                    st.power_plans = updated;
                                }
                            }
                            status = Some(format!("{} mode applied ({name})", mode.label()));
                        }
                        Err(e) => err = Some(e.to_string()),
                    }
                }
            }
        }
        WorkerCommand::ApplyProfile(name) => {
            let profile_opt = shared.lock().ok().and_then(|mut st| {
                st.profiles.set_active(&name).ok().cloned()
            });
            if let Some(p) = profile_opt {
                fan.set_mode(p.fan_mode);
                let _ = backend.apply_fan_state(fan.state());
                let _ = backend.set_sound_mode(p.audio_mode);
                let _ = backend.set_display_power_saver(p.display_power_saver);
                let _ = backend.set_win_key(p.win_key_enabled);
                let _ = backend.set_backlight_30s(p.backlight_30s);
                if !use_mock {
                    if let Ok(plans) = list_power_plans() {
                        if let Some(target) = select_plan_for_mode(&plans, p.performance_mode) {
                            let _ = set_active_power_plan(&target.guid);
                        }
                    }
                    if let Ok(st) = shared.lock() {
                        let _ = st.profiles.save(&ProfileStore::default_path());
                    }
                }
                if let Ok(mut st) = shared.lock() {
                    st.fan_state = fan.state().clone();
                    st.toggles.sound_mode = Some(p.audio_mode);
                    st.toggles.display_power_saver = Some(p.display_power_saver);
                    st.toggles.win_key_enabled = Some(p.win_key_enabled);
                    st.toggles.backlight_30s = Some(p.backlight_30s);
                }
                status = Some(format!("Profile \"{}\" applied", p.name));
            }
        }
        WorkerCommand::RefreshPlans => {
            if !use_mock {
                if let Ok(plans) = list_power_plans() {
                    if let Ok(mut st) = shared.lock() {
                        st.power_plans = plans;
                    }
                }
            }
        }
    }

    if let Ok(mut st) = shared.lock() {
        if let Some(s) = status {
            st.last_status = s;
            st.last_error = None;
        }
        if let Some(e) = err {
            st.last_error = Some(e);
        }
    }
}

