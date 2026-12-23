use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustsense_core::{
    now_epoch_ms, AudioMode, CapabilityReport, CustomFanTarget, DeviceToggles, FanControlState,
    FanMode, FanSpec, FeatureStatus, GpuModeCapability, GpuTelemetry, Result, RustSenseError,
    TelemetrySnapshot,
};
use serde_json::{json, Value};

use crate::acer_protocol::{result_code, AcerTcpClient, AGENT_PORT, SYSMON_PORT};
use crate::backend::HardwareBackend;
use crate::nvidia::query_nvidia_gpu;
use crate::win32::{
    read_display_mode, read_hklm_dword, read_hklm_string, read_memory_status, read_power_status,
    CpuUsageSampler,
};

const REG_AGENT: &str = r"SOFTWARE\OEM\AcerAgentService";
const REG_AGENT_ADV: &str = r"SOFTWARE\OEM\AcerAgentService\AdvanceSettings";

/// Live backend talking to Acer's verified local agent/sysmon TCP endpoints,
/// enhanced with direct NVIDIA GPU telemetry (`nvidia-smi`) and native Win32 APIs.
pub struct AcerServiceBackend {
    agent: AcerTcpClient,
    sysmon: AcerTcpClient,
    caps: CapabilityReport,
    cpu_sampler: CpuUsageSampler,
    cached_gpu: Arc<Mutex<Option<GpuTelemetry>>>,
    gpu_poll_in_flight: Arc<AtomicBool>,
    last_gpu_poll: Option<Instant>,
    cached_battery_meta: Option<(Option<u32>, Option<u32>, Option<u32>)>,
}

impl AcerServiceBackend {
    pub fn connect() -> Result<Self> {
        let agent = AcerTcpClient::new(AGENT_PORT);
        let sysmon = AcerTcpClient::new(SYSMON_PORT);
        if !agent.is_reachable() && !sysmon.is_reachable() {
            return Err(RustSenseError::BackendUnavailable(
                "neither AcerAgentService (46933) nor AcerSysMonitorService (46753) is listening"
                    .into(),
            ));
        }

        let mut caps = probe_capabilities(&agent, &sysmon);
        caps.backend_name = "AcerServiceBackend (46933/46753 + NVML + Win32)".to_string();

        Ok(Self {
            agent,
            sysmon,
            caps,
            cpu_sampler: CpuUsageSampler::new(),
            cached_gpu: Arc::new(Mutex::new(None)),
            gpu_poll_in_flight: Arc::new(AtomicBool::new(false)),
            last_gpu_poll: None,
            cached_battery_meta: None,
        })
    }

    pub fn set_battery_metadata(
        &mut self,
        full_mwh: Option<u32>,
        design_mwh: Option<u32>,
        cycles: Option<u32>,
    ) {
        self.cached_battery_meta = Some((full_mwh, design_mwh, cycles));
    }

    /// Triggers an asynchronous GPU poll when the throttle interval expires so the
    /// shared `ServiceState` mutex is never held across an external `nvidia-smi` call.
    fn poll_gpu_throttled(&mut self) -> Option<GpuTelemetry> {
        let should_poll = self
            .last_gpu_poll
            .map_or(true, |t| t.elapsed() >= Duration::from_millis(1500));
        if should_poll && !self.gpu_poll_in_flight.swap(true, Ordering::AcqRel) {
            self.last_gpu_poll = Some(Instant::now());
            let slot = Arc::clone(&self.cached_gpu);
            let flag = Arc::clone(&self.gpu_poll_in_flight);
            let _ = std::thread::Builder::new()
                .name("rustsense-gpu".into())
                .spawn(move || {
                    let result = query_nvidia_gpu();
                    if let Ok(mut guard) = slot.lock() {
                        *guard = result;
                    }
                    flag.store(false, Ordering::Release);
                });
        }
        self.cached_gpu.lock().ok().and_then(|g| g.clone())
    }
}

impl HardwareBackend for AcerServiceBackend {
    fn name(&self) -> &str {
        &self.caps.backend_name
    }

    fn capabilities(&self) -> &CapabilityReport {
        &self.caps
    }

    fn read_telemetry(&mut self) -> Result<TelemetrySnapshot> {
        let mut snap = TelemetrySnapshot {
            timestamp_ms: now_epoch_ms(),
            source_tag: "acer-sysmon+nvml+win32".to_string(),
            ..Default::default()
        };

        let mut sysmon_ok = false;
        if let Ok(resp) = self.sysmon.get_monitor_data() {
            if result_code(&resp) == Some(0) {
                if let Some(d) = resp.get("data") {
                    sysmon_ok = true;
                    snap.cpu_temp_c = d.get("CPU_TEMPERATURE").and_then(as_f32_pos);
                    snap.sys_temp_c = d.get("SYS1_TEMPERATURE").and_then(as_f32_pos);
                    snap.cpu_usage_pct = d
                        .get("CPU_USAGE")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                        .clamp(0.0, 100.0) as f32;
                    snap.cpu_freq_mhz = d.get("CPU_FREQUENCY").and_then(as_f32_pos);
                    snap.cpu_max_freq_mhz = d.get("CPU_MAX_FREQUENCY").and_then(as_f32_pos);
                    if let Some(arr) = d.get("CPU_CORE_FREQUENCY").and_then(|v| v.as_array()) {
                        snap.cpu_core_freqs_mhz = arr
                            .iter()
                            .filter_map(|v| v.as_f64().map(|x| x as f32))
                            .collect();
                    }
                    snap.cpu_fan_rpm = d.get("CPU_FANSPEED").and_then(as_u32);
                    snap.gpu_fan_rpm = d.get("GPU1_FANSPEED").and_then(as_u32);
                    snap.sys_fan_rpm = d.get("SYS1_FANSPEED").and_then(as_u32);
                    snap.ram_usage_pct = d
                        .get("RAM_USAGE")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                        .clamp(0.0, 100.0) as f32;
                    snap.ram_total_mb =
                        d.get("RAM_TOTAL").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    snap.ram_used_mb = snap.ram_total_mb * (snap.ram_usage_pct / 100.0);
                    snap.ram_freq_mhz = d.get("RAM_FREQUENCY").and_then(as_f32_pos);
                    snap.wifi_down_kbps = d
                        .get("WIFI_DOWNLOAD")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0) as f32;
                    snap.wifi_up_kbps =
                        d.get("WIFI_UPLOAD").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    snap.eth_down_kbps = d
                        .get("ETHERNET_DOWNLOAD")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0) as f32;
                    snap.eth_up_kbps = d
                        .get("ETHERNET_UPLOAD")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0) as f32;

                    // Fallback GPU object from SysMon if NVIDIA query is unavailable
                    let gpu_usage = d
                        .get("GPU1_USAGE")
                        .and_then(|v| v.as_f64())
                        .map(|x| x as f32);
                    let gpu_temp = d.get("GPU1_TEMPERATURE").and_then(as_f32_pos);
                    let gpu_freq = d.get("GPU1_FREQUENCY").and_then(as_u32);
                    let gpu_max_freq = d.get("GPU1_MAX_FREQUENCY").and_then(as_u32);
                    let gpu_idle = d.get("GPU1_IDLE_STATUS").and_then(as_u32).unwrap_or(0) == 1;
                    snap.gpu = Some(GpuTelemetry {
                        name: "NVIDIA GeForce RTX 5050 Laptop GPU".to_string(),
                        temperature_c: gpu_temp,
                        usage_pct: gpu_usage,
                        clock_mhz: gpu_freq,
                        max_clock_mhz: gpu_max_freq,
                        is_idle: gpu_idle,
                        ..Default::default()
                    });
                }
            }
        }

        if !sysmon_ok {
            snap.cpu_usage_pct = self.cpu_sampler.sample();
            let (ram_pct, used_mb, total_mb) = read_memory_status();
            snap.ram_usage_pct = ram_pct;
            snap.ram_used_mb = used_mb;
            snap.ram_total_mb = total_mb;
            snap.source_tag = "win32+nvml".to_string();
        }

        // Prefer direct NVIDIA telemetry for real temp, power draw, VRAM, and clocks
        if let Some(nv) = self.poll_gpu_throttled() {
            snap.total_power_watts = nv.power_watts;
            snap.gpu = Some(nv);
        }

        let mut batt = read_power_status();
        if let Some((full, design, cycles)) = self.cached_battery_meta {
            batt.full_charge_capacity_mwh = full;
            batt.design_capacity_mwh = design;
            batt.cycle_count = cycles;
        }
        snap.battery = batt;
        snap.active_refresh_hz = read_display_mode().map(|(_, _, hz)| hz);

        Ok(snap)
    }

    fn read_fan_state(&mut self) -> Result<FanControlState> {
        let resp = self.agent.get_updated_data("FAN_CONTROL")?;
        if result_code(&resp) != Some(0) {
            return Err(RustSenseError::CommandFailed {
                code: result_code(&resp).unwrap_or(-1),
                message: "FAN_CONTROL read failed".into(),
            });
        }
        let d = resp
            .get("data")
            .ok_or_else(|| RustSenseError::Protocol("missing data".into()))?;
        let mode = match d.get("mode").and_then(|v| v.as_u64()).unwrap_or(0) {
            1 => FanMode::Max,
            2 => FanMode::Custom,
            _ => FanMode::Auto,
        };
        let targets = d
            .get("custom_fan_data")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|item| CustomFanTarget {
                        fan_name: item
                            .get("fan_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("FAN")
                            .to_string(),
                        fan_index: item.get("fan_index").and_then(|v| v.as_u64()).unwrap_or(0)
                            as u32,
                        auto: item
                            .get("fan_custom_auto")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(1)
                            != 0,
                        speed_pct: item
                            .get("fan_custom_speed")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0)
                            .min(100) as u8,
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(FanControlState {
            mode,
            targets,
            emergency_override_active: false,
        })
    }

    fn apply_fan_state(&mut self, state: &FanControlState) -> Result<()> {
        let custom_data: Vec<Value> = state
            .targets
            .iter()
            .map(|t| {
                json!({
                    "fan_custom_auto": if t.auto { 1 } else { 0 },
                    "fan_custom_speed": t.speed_pct.min(100),
                    "fan_index": t.fan_index,
                    "fan_name": t.fan_name,
                })
            })
            .collect();
        let param = json!({
            "mode": state.mode as u32,
            "custom_fan_data": custom_data,
        });
        let _ = self.agent.set_device_data("FAN_CONTROL", param)?;
        Ok(())
    }

    fn read_toggles(&mut self) -> Result<DeviceToggles> {
        let get_status = |func: &str| -> Option<bool> {
            let resp = self.agent.get_updated_data(func).ok()?;
            if result_code(&resp) != Some(0) {
                return None;
            }
            resp.get("data")
                .and_then(|d| d.get("status"))
                .and_then(|v| v.as_u64())
                .map(|x| x != 0)
        };
        let sound_mode = self
            .agent
            .get_updated_data("SOUND_MODE")
            .ok()
            .filter(|r| result_code(r) == Some(0))
            .and_then(|r| r.get("data")?.get("mode")?.as_u64())
            .and_then(|m| AudioMode::from_code(m as u32));
        let display_ps = read_hklm_dword(
            r"SOFTWARE\OEM\AcerSysMonitorService\AdvanceSettings",
            "AutoRefreshRate",
        )
        .map(|v| v != 0);

        Ok(DeviceToggles {
            backlight_30s: get_status("BACKLIGHT_30S"),
            sticky_key: get_status("STICKY_KEY"),
            win_key_enabled: get_status("WIN_KEY"),
            battery_boost: get_status("BATTERY_BOOST"),
            display_power_saver: display_ps,
            sound_mode,
        })
    }

    fn set_backlight_30s(&mut self, enabled: bool) -> Result<()> {
        let _ = self
            .agent
            .set_device_data("BACKLIGHT_30S", json!({ "status": u32::from(enabled) }))?;
        Ok(())
    }

    fn set_sticky_key(&mut self, enabled: bool) -> Result<()> {
        let _ = self
            .agent
            .set_device_data("STICKY_KEY", json!({ "status": u32::from(enabled) }))?;
        Ok(())
    }

    fn set_win_key(&mut self, enabled: bool) -> Result<()> {
        let _ = self
            .agent
            .set_device_data("WIN_KEY", json!({ "status": u32::from(enabled) }))?;
        Ok(())
    }

    fn set_sound_mode(&mut self, mode: AudioMode) -> Result<()> {
        let _ = self.agent.set_device_data(
            "SOUND_MODE",
            json!({ "mode": mode as u32, "function": "DTS" }),
        )?;
        Ok(())
    }

    fn set_display_power_saver(&mut self, enabled: bool) -> Result<()> {
        let _ = self
            .sysmon
            .set_device_data("AUTO_REFRESH_RATE", json!({ "status": u32::from(enabled) }))?;
        Ok(())
    }
}

/// Pure native Windows fallback when Acer services are stopped or absent.
pub struct NativeWindowsBackend {
    caps: CapabilityReport,
    cpu_sampler: CpuUsageSampler,
    cached_gpu: Option<GpuTelemetry>,
    last_gpu_poll: Option<Instant>,
}

impl NativeWindowsBackend {
    pub fn new() -> Self {
        let caps = CapabilityReport {
            model_name: read_hklm_string(REG_AGENT, "Model_Name_1st")
                .unwrap_or_else(|| "Windows PC".to_string()),
            backend_name: "NativeWindowsBackend (Win32 + NVML)".to_string(),
            telemetry_cpu: FeatureStatus::SoftwareManaged,
            telemetry_gpu: if query_nvidia_gpu().is_some() {
                FeatureStatus::HardwareVerified
            } else {
                FeatureStatus::Unknown
            },
            telemetry_fans: FeatureStatus::UnavailableFallback(),
            telemetry_battery: FeatureStatus::SoftwareManaged,
            performance_profiles: FeatureStatus::SoftwareManaged,
            fan_control: FeatureStatus::Unknown,
            gpu_overclocking: FeatureStatus::Unsupported,
            lcd_overdrive: FeatureStatus::Unsupported,
            ..Default::default()
        };
        Self {
            caps,
            cpu_sampler: CpuUsageSampler::new(),
            cached_gpu: None,
            last_gpu_poll: None,
        }
    }
}

trait FeatureStatusExt {
    #[allow(non_snake_case)]
    fn UnavailableFallback() -> FeatureStatus {
        FeatureStatus::Unknown
    }
}
impl FeatureStatusExt for FeatureStatus {}

impl Default for NativeWindowsBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl HardwareBackend for NativeWindowsBackend {
    fn name(&self) -> &str {
        &self.caps.backend_name
    }

    fn capabilities(&self) -> &CapabilityReport {
        &self.caps
    }

    fn read_telemetry(&mut self) -> Result<TelemetrySnapshot> {
        let (ram_pct, used_mb, total_mb) = read_memory_status();
        let should_poll = self
            .last_gpu_poll
            .map_or(true, |t| t.elapsed() >= Duration::from_millis(1500));
        if should_poll {
            self.cached_gpu = query_nvidia_gpu();
            self.last_gpu_poll = Some(Instant::now());
        }
        let gpu = self.cached_gpu.clone();
        Ok(TelemetrySnapshot {
            timestamp_ms: now_epoch_ms(),
            cpu_usage_pct: self.cpu_sampler.sample(),
            ram_usage_pct: ram_pct,
            ram_used_mb: used_mb,
            ram_total_mb: total_mb,
            total_power_watts: gpu.as_ref().and_then(|g| g.power_watts),
            gpu,
            battery: read_power_status(),
            active_refresh_hz: read_display_mode().map(|(_, _, hz)| hz),
            source_tag: "win32-fallback".to_string(),
            ..Default::default()
        })
    }

    fn read_fan_state(&mut self) -> Result<FanControlState> {
        Err(RustSenseError::UnsupportedFeature(
            "fan control requires AcerAgentService or elevated WMI backend".into(),
        ))
    }

    fn apply_fan_state(&mut self, _state: &FanControlState) -> Result<()> {
        Err(RustSenseError::UnsupportedFeature(
            "fan control requires AcerAgentService or elevated WMI backend".into(),
        ))
    }

    fn read_toggles(&mut self) -> Result<DeviceToggles> {
        Ok(DeviceToggles::default())
    }

    fn set_backlight_30s(&mut self, _enabled: bool) -> Result<()> {
        Err(RustSenseError::UnsupportedFeature(
            "AcerAgentService unavailable".into(),
        ))
    }

    fn set_sticky_key(&mut self, _enabled: bool) -> Result<()> {
        Err(RustSenseError::UnsupportedFeature(
            "AcerAgentService unavailable".into(),
        ))
    }

    fn set_win_key(&mut self, _enabled: bool) -> Result<()> {
        Err(RustSenseError::UnsupportedFeature(
            "AcerAgentService unavailable".into(),
        ))
    }

    fn set_sound_mode(&mut self, _mode: AudioMode) -> Result<()> {
        Err(RustSenseError::UnsupportedFeature(
            "AcerAgentService unavailable".into(),
        ))
    }

    fn set_display_power_saver(&mut self, _enabled: bool) -> Result<()> {
        Err(RustSenseError::UnsupportedFeature(
            "AcerSysMonitorService unavailable".into(),
        ))
    }
}

fn probe_capabilities(agent: &AcerTcpClient, sysmon: &AcerTcpClient) -> CapabilityReport {
    let mut caps = CapabilityReport {
        model_name: read_hklm_string(REG_AGENT, "Model_Name_1st")
            .unwrap_or_else(|| "Acer Nitro".to_string()),
        telemetry_battery: FeatureStatus::HardwareVerified,
        performance_profiles: FeatureStatus::SoftwareManaged,
        ..Default::default()
    };

    if let Ok(r) = agent.init_query("VERSION") {
        if result_code(&r) == Some(0) {
            caps.agent_service_version = r.get("data").and_then(|v| v.as_str()).map(String::from);
        }
    }

    if let Ok(r) = agent.init_query("SUPPORT_FAN_CONTROL") {
        if result_code(&r) == Some(0) {
            if let Some(arr) = r.get("data").and_then(|v| v.as_array()) {
                caps.fan_specs = arr
                    .iter()
                    .map(|item| FanSpec {
                        name: item
                            .get("fan_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("FAN")
                            .to_string(),
                        index: item.get("fan_index").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                        min_speed_pct: item
                            .get("fan_custom_min_speed")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u8,
                        max_speed_pct: item
                            .get("fan_custom_max_speed")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(100) as u8,
                    })
                    .collect();
                if !caps.fan_specs.is_empty() {
                    caps.fan_control = FeatureStatus::Supported;
                }
            }
        }
    }

    if let Ok(r) = agent.init_query("SUPPORT_OVERCLOCKING_MODE_CAPABILITY") {
        caps.gpu_overclocking = if result_code(&r) == Some(0) {
            FeatureStatus::Supported
        } else {
            FeatureStatus::Unsupported
        };
    }

    let dgpu_flag = read_hklm_dword(REG_AGENT_ADV, "dgpu_mode_capability").unwrap_or(0);
    let discrete_sup = read_hklm_dword(REG_AGENT_ADV, "discrete_gpu_support").unwrap_or(0) != 0;
    caps.gpu_mode_detail = GpuModeCapability {
        discrete_supported: discrete_sup,
        dgpu_mode_flag: dgpu_flag,
    };
    caps.gpu_mode_switch = if discrete_sup {
        FeatureStatus::Supported
    } else {
        FeatureStatus::Unsupported
    };

    if let Ok(r) = agent.init_query("SUPPORT_AUDIO_MODE") {
        if result_code(&r) == Some(0) {
            if let Some(arr) = r.get("data").and_then(|v| v.as_array()) {
                caps.supported_audio_modes = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
                caps.audio_modes = FeatureStatus::HardwareVerified;
            }
        }
    }

    if let Ok(r) = agent.init_query("SUPPORT_KEYBOARD_INFO") {
        if result_code(&r) == Some(0) {
            if let Some(d) = r.get("data") {
                caps.keyboard_led_type = d.get("keyboard_led_type").and_then(as_u32);
                caps.keyboard_color_control = d
                    .get("keyboard_backlight_color_control")
                    .and_then(as_u32)
                    .unwrap_or(0)
                    != 0;
                caps.lightbar_type = d.get("lightbar_type").and_then(as_u32);
                caps.keyboard_lighting = if caps.keyboard_led_type.is_some() {
                    FeatureStatus::Supported
                } else {
                    FeatureStatus::Unsupported
                };
            }
        }
    }

    if let Ok(r) = agent.init_query("SUPPORT_EC_HID_INFO") {
        if result_code(&r) == Some(0) {
            if let Some(d) = r.get("data") {
                caps.ec_hid_supported = true;
                caps.ec_hid_version = d.get("version").and_then(|v| v.as_str()).map(String::from);
                caps.ec_hid_oc_capability = d.get("capability").and_then(as_u32);
            }
        }
    }

    if let Ok(r) = agent.init_query("SUPPORT_LCD_OVERDRIVE") {
        let val = r
            .get("data")
            .and_then(|d| d.as_array())
            .and_then(|a| a.first())
            .and_then(as_u32)
            .unwrap_or(0);
        caps.lcd_overdrive = if result_code(&r) == Some(0) && val != 0 {
            FeatureStatus::Supported
        } else {
            FeatureStatus::Unsupported
        };
    }

    if let Ok(r) = agent.init_query("SUPPORT_CUSTOM_BOOT_LOGO") {
        if result_code(&r) == Some(0) {
            if let Some(arr) = r.get("data").and_then(|d| d.as_array()) {
                let supported = arr.first().and_then(as_u32).unwrap_or(0) != 0;
                caps.custom_boot_logo = if supported {
                    FeatureStatus::Supported
                } else {
                    FeatureStatus::Unsupported
                };
                caps.custom_boot_logo_resolution =
                    arr.get(1).and_then(|v| v.as_str()).map(String::from);
            }
        }
    }

    if let Ok(r) = sysmon.init_query("SUPPORT_DISPLAY_POWER_SAVER") {
        caps.display_power_saver =
            if result_code(&r) == Some(0) && r.get("data").and_then(as_u32).unwrap_or(0) != 0 {
                FeatureStatus::HardwareVerified
            } else {
                FeatureStatus::Unsupported
            };
    }

    let sysmon_up = sysmon.is_reachable();
    if sysmon_up {
        caps.telemetry_cpu = FeatureStatus::HardwareVerified;
        caps.telemetry_fans = FeatureStatus::HardwareVerified;
        caps.telemetry_network = FeatureStatus::HardwareVerified;
        caps.telemetry_gpu = FeatureStatus::HardwareVerified;
    } else if query_nvidia_gpu().is_some() {
        caps.telemetry_gpu = FeatureStatus::HardwareVerified;
    } else {
        caps.telemetry_gpu = FeatureStatus::Unknown;
    }

    caps.backlight_30s_timeout = if agent.get_updated_data("BACKLIGHT_30S").is_ok() {
        FeatureStatus::HardwareVerified
    } else {
        FeatureStatus::Unknown
    };
    caps.sticky_key_control = if agent.get_updated_data("STICKY_KEY").is_ok() {
        FeatureStatus::HardwareVerified
    } else {
        FeatureStatus::Unknown
    };
    caps.win_key_lock = if agent.get_updated_data("WIN_KEY").is_ok() {
        FeatureStatus::HardwareVerified
    } else {
        FeatureStatus::Unknown
    };
    caps.battery_boost = if agent.get_updated_data("BATTERY_BOOST").is_ok() {
        FeatureStatus::HardwareVerified
    } else {
        FeatureStatus::Unknown
    };

    caps
}

fn as_f32_pos(v: &Value) -> Option<f32> {
    let f = v.as_f64()? as f32;
    (f > 0.0).then_some(f)
}

fn as_u32(v: &Value) -> Option<u32> {
    v.as_u64().map(|x| x as u32)
}
