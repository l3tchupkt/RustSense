//! Single background IPC client thread connecting `rustsense.exe` to `rustsense-service.exe`.
//!
//! Enforces strict separation: the UI process never accesses WMI, NVML, or Acer TCP sockets directly.

use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustsense_core::{
    AudioMode, FanCurve, FanMode, IpcRequest, IpcResponse, PerformanceMode, ProfilePayload,
    SamplingMode, TelemetryPoint,
};
use rustsense_service::IpcClient;

use crate::platform::notify_hwnd;
use crate::state::AppState;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub enum ServiceCommand {
    SetFanMode(FanMode),
    SetCustomFan {
        fan_name: String,
        auto: bool,
        speed_pct: u8,
    },
    SetFanCurve(FanCurve),
    ClearFanCurve,
    ApplyProfile(String),
    UpsertProfile(ProfilePayload),
    RenameProfile {
        old_name: String,
        new_name: String,
    },
    DeleteProfile(String),
    SetPerformanceMode(PerformanceMode),
    SetPowerPlan(String),
    SetSoundMode(AudioMode),
    SetBacklight30s(bool),
    SetStickyKey(bool),
    SetWinKey(bool),
    SetDisplayPowerSaver(bool),
    SetSamplingIntervalMs(u64),
    SetSamplingMode(SamplingMode),
    ClearHistory,
    RunCheckup,
    RefreshMetadata,
    ReconnectNow,
}

pub struct IpcWorker {
    pub tx: Sender<ServiceCommand>,
    pub paused: Arc<AtomicBool>,
    pub sampling_ms: Arc<AtomicU64>,
    hwnd_raw: Arc<AtomicIsize>,
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl IpcWorker {
    pub fn spawn(
        state: Arc<Mutex<AppState>>,
        use_mock: bool,
        auto_start_service: bool,
        initial_sampling_ms: u64,
    ) -> Self {
        let (tx, rx): (Sender<ServiceCommand>, Receiver<ServiceCommand>) = mpsc::channel();
        let paused = Arc::new(AtomicBool::new(false));
        let sampling_ms = Arc::new(AtomicU64::new(initial_sampling_ms.clamp(500, 10_000)));
        let hwnd_raw = Arc::new(AtomicIsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));

        let paused_bg = Arc::clone(&paused);
        let sampling_bg = Arc::clone(&sampling_ms);
        let hwnd_bg = Arc::clone(&hwnd_raw);
        let shutdown_bg = Arc::clone(&shutdown);

        let handle = std::thread::Builder::new()
            .name("rustsense-ipc".into())
            .spawn(move || {
                let client = IpcClient::default();
                let mut owned_service: Option<Child> = None;

                if !client.ping() && auto_start_service {
                    owned_service = spawn_sibling_service(use_mock);
                    for _ in 0..40 {
                        if shutdown_bg.load(Ordering::Relaxed) || client.ping() {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }

                let mut connected = hydrate_initial(&client, &state);
                notify_hwnd(hwnd_bg.load(Ordering::Relaxed));

                let mut last_meta_retry = Instant::now();
                let mut last_reconnect_attempt = Instant::now();
                let mut last_toggle_sync = Instant::now();

                while !shutdown_bg.load(Ordering::Relaxed) {
                    let timeout = if paused_bg.load(Ordering::Relaxed) {
                        Duration::from_millis(500)
                    } else {
                        Duration::from_millis(
                            sampling_bg.load(Ordering::Relaxed).clamp(500, 10_000),
                        )
                    };

                    match rx.recv_timeout(timeout) {
                        Ok(cmd) => {
                            process_command(
                                cmd,
                                &client,
                                &state,
                                &mut connected,
                                use_mock,
                                &mut owned_service,
                            );
                            while let Ok(next) = rx.try_recv() {
                                process_command(
                                    next,
                                    &client,
                                    &state,
                                    &mut connected,
                                    use_mock,
                                    &mut owned_service,
                                );
                            }
                            notify_hwnd(hwnd_bg.load(Ordering::Relaxed));
                            continue;
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }

                    if paused_bg.load(Ordering::Relaxed) {
                        continue;
                    }

                    if !connected {
                        if last_reconnect_attempt.elapsed() >= Duration::from_secs(2) {
                            last_reconnect_attempt = Instant::now();
                            if client.ping() {
                                connected = hydrate_initial(&client, &state);
                                notify_hwnd(hwnd_bg.load(Ordering::Relaxed));
                            }
                        }
                        continue;
                    }

                    match client.send(&IpcRequest::GetTelemetry) {
                        Ok(IpcResponse::Telemetry(snap)) => {
                            let pt = TelemetryPoint::from_snapshot(&snap);
                            let mut changed = false;
                            if let Ok(mut st) = state.lock() {
                                let prev_ts = st.latest.as_ref().map(|l| l.timestamp_ms);
                                if prev_ts != Some(snap.timestamp_ms) {
                                    st.service_connected = true;
                                    st.latest = Some(snap);
                                    st.push_point(pt);
                                    changed = true;
                                }
                            }
                            if changed {
                                notify_hwnd(hwnd_bg.load(Ordering::Relaxed));
                            }
                        }
                        Ok(IpcResponse::Error { message }) => {
                            if let Ok(mut st) = state.lock() {
                                st.error_message = Some(message);
                            }
                            notify_hwnd(hwnd_bg.load(Ordering::Relaxed));
                        }
                        Err(e) => {
                            connected = false;
                            if let Ok(mut st) = state.lock() {
                                st.service_connected = false;
                                st.status_message = "Service disconnected — retrying...".into();
                                st.error_message = Some(e.to_string());
                            }
                            notify_hwnd(hwnd_bg.load(Ordering::Relaxed));
                        }
                        _ => {}
                    }

                    let need_meta = state
                        .lock()
                        .map(|s| s.system_info.cpu_name.is_empty())
                        .unwrap_or(false);
                    if need_meta && last_meta_retry.elapsed() >= Duration::from_secs(2) {
                        last_meta_retry = Instant::now();
                        if let Ok(IpcResponse::SystemInfo(info)) =
                            client.send(&IpcRequest::GetSystemInfo)
                        {
                            if !info.cpu_name.is_empty() {
                                if let Ok(mut st) = state.lock() {
                                    st.system_info = info;
                                }
                                notify_hwnd(hwnd_bg.load(Ordering::Relaxed));
                            }
                        }
                    }

                    if last_toggle_sync.elapsed() >= Duration::from_secs(15) {
                        last_toggle_sync = Instant::now();
                        if let Ok(IpcResponse::Toggles(t)) = client.send(&IpcRequest::GetToggles) {
                            if let Ok(mut st) = state.lock() {
                                st.toggles = t;
                            }
                        }
                        if let Ok(IpcResponse::FanState(fs)) = client.send(&IpcRequest::GetFanState)
                        {
                            if let Ok(mut st) = state.lock() {
                                st.fan_state = fs;
                            }
                        }
                    }
                }

                // Cleanly stop only the service child spawned by this UI process.
                if let Some(mut child) = owned_service {
                    let _ = client.send(&IpcRequest::Shutdown);
                    for _ in 0..10 {
                        if matches!(child.try_wait(), Ok(Some(_))) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                }
            })
            .expect("failed to spawn rustsense-ipc thread");

        Self {
            tx,
            paused,
            sampling_ms,
            hwnd_raw,
            shutdown,
            handle: Some(handle),
        }
    }

    pub fn bind_hwnd(&self, hwnd_raw: isize) {
        self.hwnd_raw.store(hwnd_raw, Ordering::Relaxed);
    }

    pub fn send(&self, cmd: ServiceCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
        let mode = if paused {
            SamplingMode::Minimized
        } else {
            SamplingMode::Normal
        };
        let _ = self.tx.send(ServiceCommand::SetSamplingMode(mode));
    }

    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for IpcWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn spawn_sibling_service(use_mock: bool) -> Option<Child> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let svc_path = dir.join("rustsense-service.exe");
    if !svc_path.exists() {
        return None;
    }
    let mut cmd = Command::new(svc_path);
    if use_mock {
        cmd.arg("--mock");
    }
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().ok()
}

fn hydrate_initial(client: &IpcClient, state: &Arc<Mutex<AppState>>) -> bool {
    let Ok(IpcResponse::Pong { version, .. }) = client.send(&IpcRequest::Ping) else {
        if let Ok(mut st) = state.lock() {
            st.service_connected = false;
            st.status_message =
                "Service offline — click Reconnect or start rustsense-service.exe".into();
        }
        return false;
    };

    let caps = match client.send(&IpcRequest::GetCapabilities) {
        Ok(IpcResponse::Capabilities(c)) => Some(c),
        _ => None,
    };
    let hist = match client.send(&IpcRequest::GetCompactHistory { max_samples: 3600 }) {
        Ok(IpcResponse::CompactHistory(h)) => Some(h),
        _ => None,
    };
    let latest = match client.send(&IpcRequest::GetTelemetry) {
        Ok(IpcResponse::Telemetry(t)) => Some(t),
        _ => None,
    };
    let fan = match client.send(&IpcRequest::GetFanState) {
        Ok(IpcResponse::FanState(f)) => Some(f),
        _ => None,
    };
    let toggles = match client.send(&IpcRequest::GetToggles) {
        Ok(IpcResponse::Toggles(t)) => Some(t),
        _ => None,
    };
    let plans = match client.send(&IpcRequest::GetPowerPlans) {
        Ok(IpcResponse::PowerPlans(p)) => Some(p),
        _ => None,
    };
    let profiles = match client.send(&IpcRequest::GetProfiles) {
        Ok(IpcResponse::ProfileList { active, profiles }) => Some((active, profiles)),
        _ => None,
    };
    let sys_info = match client.send(&IpcRequest::GetSystemInfo) {
        Ok(IpcResponse::SystemInfo(s)) => Some(s),
        _ => None,
    };

    if let Ok(mut st) = state.lock() {
        st.service_connected = true;
        st.service_version = version;
        st.status_message = "Connected to RustSense service".into();
        st.error_message = None;
        if let Some(c) = caps {
            st.capabilities = c;
        }
        if let Some(h) = hist {
            st.history = h;
        }
        if let Some(t) = latest {
            let pt = TelemetryPoint::from_snapshot(&t);
            st.latest = Some(t);
            if st.history.is_empty() {
                st.history.push(pt);
            }
        }
        if let Some(f) = fan {
            for target in &f.targets {
                if target.fan_name.eq_ignore_ascii_case("CPU") && target.speed_pct >= 30 {
                    st.cpu_slider_pct = target.speed_pct;
                } else if target.fan_name.eq_ignore_ascii_case("GPU") && target.speed_pct >= 30 {
                    st.gpu_slider_pct = target.speed_pct;
                }
            }
            st.fan_state = f;
        }
        if let Some(t) = toggles {
            st.toggles = t;
        }
        if let Some(p) = plans {
            st.power_plans = p;
        }
        if let Some((active, list)) = profiles {
            st.active_profile = active;
            st.profiles = list;
        }
        if let Some(s) = sys_info {
            st.system_info = s;
        }
    }
    true
}

fn process_command(
    cmd: ServiceCommand,
    client: &IpcClient,
    state: &Arc<Mutex<AppState>>,
    connected: &mut bool,
    use_mock: bool,
    owned_service: &mut Option<Child>,
) {
    let set_status = |msg: String, err: Option<String>| {
        if let Ok(mut st) = state.lock() {
            st.status_message = msg;
            st.error_message = err;
        }
    };

    match cmd {
        ServiceCommand::ReconnectNow => {
            if !client.ping() && owned_service.is_none() {
                *owned_service = spawn_sibling_service(use_mock);
                for _ in 0..30 {
                    if client.ping() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            *connected = hydrate_initial(client, state);
        }
        ServiceCommand::SetFanMode(mode) => match client.send(&IpcRequest::SetFanMode { mode }) {
            Ok(IpcResponse::FanState(fs)) => {
                if let Ok(mut st) = state.lock() {
                    st.fan_state = fs;
                    st.curve_edit_state = crate::state::CurveEditState::Saved;
                    st.status_message = format!("Fan mode set to {}", mode.label());
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => {
                set_status("Fan mode rejected".into(), Some(message))
            }
            Err(e) => {
                *connected = false;
                set_status("Service disconnected".into(), Some(e.to_string()));
            }
            _ => {}
        },
        ServiceCommand::SetCustomFan {
            fan_name,
            auto,
            speed_pct,
        } => {
            match client.send(&IpcRequest::SetCustomFanSpeed {
                fan_name: fan_name.clone(),
                auto,
                speed_pct,
            }) {
                Ok(IpcResponse::FanState(fs)) => {
                    if let Ok(mut st) = state.lock() {
                        st.fan_state = fs;
                        st.status_message = format!("{fan_name} fan set to {speed_pct}%");
                        st.error_message = None;
                    }
                }
                Ok(IpcResponse::Error { message }) => {
                    set_status("Fan update failed".into(), Some(message))
                }
                Err(e) => set_status("IPC error".into(), Some(e.to_string())),
                _ => {}
            }
        }
        ServiceCommand::SetFanCurve(curve) => {
            match client.send(&IpcRequest::SetFanCurve(curve.clone())) {
                Ok(IpcResponse::FanState(fs)) => {
                    if let Ok(mut st) = state.lock() {
                        st.fan_state = fs;
                        st.saved_curve = curve;
                        st.curve_edit_state = crate::state::CurveEditState::Active;
                        st.status_message = "Custom fan curve applied & active".into();
                        st.error_message = None;
                    }
                }
                Ok(IpcResponse::Error { message }) => {
                    set_status("Curve rejected".into(), Some(message))
                }
                Err(e) => set_status("IPC error".into(), Some(e.to_string())),
                _ => {}
            }
        }
        ServiceCommand::ClearFanCurve => match client.send(&IpcRequest::ClearFanCurve) {
            Ok(IpcResponse::FanState(fs)) => {
                if let Ok(mut st) = state.lock() {
                    st.fan_state = fs;
                    st.curve_edit_state = crate::state::CurveEditState::Saved;
                    st.status_message = "Restored Auto fan control".into();
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => {
                set_status("Restore Auto failed".into(), Some(message))
            }
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::ApplyProfile(name) => {
            match client.send(&IpcRequest::ApplyProfile { name: name.clone() }) {
                Ok(IpcResponse::Ok) => {
                    let _ = hydrate_initial(client, state);
                    set_status(format!("Profile \"{name}\" applied"), None);
                }
                Ok(IpcResponse::Error { message }) => {
                    let _ = hydrate_initial(client, state);
                    set_status(
                        format!("Profile \"{name}\" partially applied"),
                        Some(message),
                    );
                }
                Err(e) => set_status("IPC error".into(), Some(e.to_string())),
                _ => {}
            }
        }
        ServiceCommand::UpsertProfile(p) => match client.send(&IpcRequest::UpsertProfile(p)) {
            Ok(IpcResponse::ProfileList { active, profiles }) => {
                if let Ok(mut st) = state.lock() {
                    st.active_profile = active;
                    st.profiles = profiles;
                    st.status_message = "Profile saved".into();
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => set_status("Save failed".into(), Some(message)),
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::RenameProfile { old_name, new_name } => {
            match client.send(&IpcRequest::RenameProfile { old_name, new_name }) {
                Ok(IpcResponse::ProfileList { active, profiles }) => {
                    if let Ok(mut st) = state.lock() {
                        st.active_profile = active;
                        st.profiles = profiles;
                        st.status_message = "Profile renamed".into();
                        st.error_message = None;
                    }
                }
                Ok(IpcResponse::Error { message }) => {
                    set_status("Rename failed".into(), Some(message))
                }
                Err(e) => set_status("IPC error".into(), Some(e.to_string())),
                _ => {}
            }
        }
        ServiceCommand::DeleteProfile(name) => match client
            .send(&IpcRequest::DeleteProfile { name })
        {
            Ok(IpcResponse::ProfileList { active, profiles }) => {
                if let Ok(mut st) = state.lock() {
                    st.active_profile = active;
                    st.profiles = profiles;
                    st.status_message = "Profile deleted".into();
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => set_status("Delete failed".into(), Some(message)),
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::SetPerformanceMode(mode) => match client
            .send(&IpcRequest::SetPerformanceMode(mode))
        {
            Ok(IpcResponse::Ok) => {
                if let Ok(IpcResponse::PowerPlans(plans)) = client.send(&IpcRequest::GetPowerPlans)
                {
                    if let Ok(mut st) = state.lock() {
                        st.power_plans = plans;
                    }
                }
                set_status(
                    format!("{} mode applied (Windows power plan)", mode.label()),
                    None,
                );
            }
            Ok(IpcResponse::Error { message }) => {
                set_status("Mode change failed".into(), Some(message))
            }
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::SetPowerPlan(guid) => match client.send(&IpcRequest::SetPowerPlan { guid })
        {
            Ok(IpcResponse::Ok) => {
                if let Ok(IpcResponse::PowerPlans(plans)) = client.send(&IpcRequest::GetPowerPlans)
                {
                    if let Ok(mut st) = state.lock() {
                        st.power_plans = plans;
                    }
                }
                set_status("Windows power plan switched".into(), None);
            }
            Ok(IpcResponse::Error { message }) => {
                set_status("Power plan switch failed".into(), Some(message))
            }
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::SetSoundMode(mode) => match client.send(&IpcRequest::SetSoundMode(mode)) {
            Ok(IpcResponse::Ok) => {
                if let Ok(mut st) = state.lock() {
                    st.toggles.sound_mode = Some(mode);
                    st.status_message = format!("DTS Audio set to {}", mode.label());
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => {
                set_status("Audio mode failed".into(), Some(message))
            }
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::SetBacklight30s(v) => match client.send(&IpcRequest::SetBacklight30s(v)) {
            Ok(IpcResponse::Ok) => {
                if let Ok(mut st) = state.lock() {
                    st.toggles.backlight_30s = Some(v);
                    st.status_message =
                        format!("Backlight 30s timeout: {}", if v { "ON" } else { "OFF" });
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => set_status("Toggle failed".into(), Some(message)),
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::SetStickyKey(v) => match client.send(&IpcRequest::SetStickyKey(v)) {
            Ok(IpcResponse::Ok) => {
                if let Ok(mut st) = state.lock() {
                    st.toggles.sticky_key = Some(v);
                    st.status_message = format!("Sticky Keys: {}", if v { "ON" } else { "OFF" });
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => set_status("Toggle failed".into(), Some(message)),
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::SetWinKey(v) => match client.send(&IpcRequest::SetWinKey(v)) {
            Ok(IpcResponse::Ok) => {
                if let Ok(mut st) = state.lock() {
                    st.toggles.win_key_enabled = Some(v);
                    st.status_message =
                        format!("Windows Key: {}", if v { "Enabled" } else { "Locked" });
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => set_status("Toggle failed".into(), Some(message)),
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::SetDisplayPowerSaver(v) => {
            match client.send(&IpcRequest::SetDisplayPowerSaver(v)) {
                Ok(IpcResponse::Ok) => {
                    if let Ok(mut st) = state.lock() {
                        st.toggles.display_power_saver = Some(v);
                        st.status_message =
                            format!("Display Power Saver: {}", if v { "ON" } else { "OFF" });
                        st.error_message = None;
                    }
                }
                Ok(IpcResponse::Error { message }) => {
                    set_status("Toggle failed".into(), Some(message))
                }
                Err(e) => set_status("IPC error".into(), Some(e.to_string())),
                _ => {}
            }
        }
        ServiceCommand::SetSamplingIntervalMs(ms) => {
            let _ = client.send(&IpcRequest::SetSamplingIntervalMs { interval_ms: ms });
        }
        ServiceCommand::SetSamplingMode(mode) => {
            let _ = client.send(&IpcRequest::SetSamplingMode(mode));
        }
        ServiceCommand::ClearHistory => {
            let _ = client.send(&IpcRequest::ClearHistory);
            if let Ok(mut st) = state.lock() {
                st.history.clear();
                st.status_message = "Telemetry history cleared".into();
            }
        }
        ServiceCommand::RunCheckup => match client.send(&IpcRequest::RunCheckup) {
            Ok(IpcResponse::Checkup(items)) => {
                if let Ok(mut st) = state.lock() {
                    st.checkup = items;
                    st.status_message = "Device checkup complete".into();
                    st.error_message = None;
                }
            }
            Ok(IpcResponse::Error { message }) => {
                set_status("Checkup failed".into(), Some(message))
            }
            Err(e) => set_status("IPC error".into(), Some(e.to_string())),
            _ => {}
        },
        ServiceCommand::RefreshMetadata => {
            if let Ok(IpcResponse::SystemInfo(info)) = client.send(&IpcRequest::GetSystemInfo) {
                if let Ok(mut st) = state.lock() {
                    st.system_info = info;
                    st.status_message = "System information refreshed".into();
                }
            }
        }
    }
}
