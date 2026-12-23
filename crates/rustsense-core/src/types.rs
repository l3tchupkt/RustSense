use serde::{Deserialize, Serialize};

/// Operating / performance profiles matching NitroSense enums where supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerformanceMode {
    Quiet = 0,
    Balanced = 1,
    Performance = 4,
    Turbo = 5,
    Eco = 6,
}

impl PerformanceMode {
    pub const ALL: [PerformanceMode; 5] = [
        Self::Quiet,
        Self::Eco,
        Self::Balanced,
        Self::Performance,
        Self::Turbo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Quiet => "Quiet",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
            Self::Turbo => "Turbo",
            Self::Eco => "Eco",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Quiet => "Low noise and conservative thermal limits",
            Self::Balanced => "Everyday balance of acoustics and speed",
            Self::Performance => "Sustained high clocks for heavy workloads",
            Self::Turbo => "Maximum cooling and power delivery on AC",
            Self::Eco => "Extended battery life with reduced power draw",
        }
    }

    pub fn from_acer_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Quiet),
            1 => Some(Self::Balanced),
            4 => Some(Self::Performance),
            5 => Some(Self::Turbo),
            6 => Some(Self::Eco),
            _ => None,
        }
    }
}

/// Fan control modes matching AcerGamingFunction / NitroSense `FAN_MODE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FanMode {
    #[default]
    Auto = 0,
    Max = 1,
    Custom = 2,
}

impl FanMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Max => "Max",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomFanTarget {
    pub fan_name: String,
    pub fan_index: u32,
    pub auto: bool,
    pub speed_pct: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanControlState {
    pub mode: FanMode,
    pub targets: Vec<CustomFanTarget>,
    pub emergency_override_active: bool,
}

impl Default for FanControlState {
    fn default() -> Self {
        Self {
            mode: FanMode::Auto,
            targets: vec![
                CustomFanTarget {
                    fan_name: "CPU".to_string(),
                    fan_index: 0,
                    auto: true,
                    speed_pct: 50,
                },
                CustomFanTarget {
                    fan_name: "GPU".to_string(),
                    fan_index: 0,
                    auto: true,
                    speed_pct: 50,
                },
            ],
            emergency_override_active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FanCurvePoint {
    pub temp_c: f32,
    pub speed_pct: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanCurve {
    pub name: String,
    pub points: Vec<FanCurvePoint>,
}

/// DTS audio presets matching verified NitroSense `DTS_SOUND_MODE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioMode {
    Music = 0,
    Movie = 1,
    Voice = 2,
    Strategy = 3,
    Rpg = 4,
    Shooter = 5,
    Custom = 6,
    #[default]
    Automatic = 10,
}

impl AudioMode {
    pub const ALL: [AudioMode; 8] = [
        Self::Automatic,
        Self::Music,
        Self::Movie,
        Self::Voice,
        Self::Strategy,
        Self::Rpg,
        Self::Shooter,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Movie => "Movie",
            Self::Voice => "Voice",
            Self::Strategy => "Strategy",
            Self::Rpg => "RPG",
            Self::Shooter => "Shooter",
            Self::Custom => "Custom",
            Self::Automatic => "Automatic",
        }
    }

    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Music),
            1 => Some(Self::Movie),
            2 => Some(Self::Voice),
            3 => Some(Self::Strategy),
            4 => Some(Self::Rpg),
            5 => Some(Self::Shooter),
            6 => Some(Self::Custom),
            10 => Some(Self::Automatic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TemperatureUnit {
    #[default]
    Celsius,
    Fahrenheit,
}

impl TemperatureUnit {
    pub fn format(self, temp_c: f32) -> String {
        match self {
            Self::Celsius => format!("{temp_c:.0}°C"),
            Self::Fahrenheit => format!("{:.0}°F", temp_c * 9.0 / 5.0 + 32.0),
        }
    }

    pub fn convert(self, temp_c: f32) -> f32 {
        match self {
            Self::Celsius => temp_c,
            Self::Fahrenheit => temp_c * 9.0 / 5.0 + 32.0,
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Self::Celsius => "°C",
            Self::Fahrenheit => "°F",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DeviceToggles {
    pub backlight_30s: Option<bool>,
    pub sticky_key: Option<bool>,
    pub win_key_enabled: Option<bool>,
    pub battery_boost: Option<bool>,
    pub display_power_saver: Option<bool>,
    pub sound_mode: Option<AudioMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BatterySnapshot {
    pub present: bool,
    pub percent: Option<u8>,
    pub ac_online: bool,
    pub charging: bool,
    pub full_charge_capacity_mwh: Option<u32>,
    pub design_capacity_mwh: Option<u32>,
    pub remaining_capacity_mwh: Option<u32>,
    pub voltage_mv: Option<u32>,
    pub cycle_count: Option<u32>,
    pub charge_rate_mw: Option<i32>,
}

impl BatterySnapshot {
    pub fn health_percent(&self) -> Option<f32> {
        match (self.full_charge_capacity_mwh, self.design_capacity_mwh) {
            (Some(full), Some(design)) if design > 0 => {
                Some(((full as f32 / design as f32) * 100.0).min(100.0))
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GpuTelemetry {
    pub name: String,
    pub driver_version: Option<String>,
    pub temperature_c: Option<f32>,
    pub usage_pct: Option<f32>,
    pub clock_mhz: Option<u32>,
    pub max_clock_mhz: Option<u32>,
    pub mem_clock_mhz: Option<u32>,
    pub vram_used_mb: Option<u32>,
    pub vram_total_mb: Option<u32>,
    pub power_watts: Option<f32>,
    pub is_idle: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TelemetrySnapshot {
    /// Unix timestamp in milliseconds.
    pub timestamp_ms: u64,
    pub cpu_temp_c: Option<f32>,
    pub sys_temp_c: Option<f32>,
    pub cpu_usage_pct: f32,
    pub cpu_freq_mhz: Option<f32>,
    pub cpu_max_freq_mhz: Option<f32>,
    pub cpu_core_freqs_mhz: Vec<f32>,
    pub cpu_fan_rpm: Option<u32>,
    pub gpu_fan_rpm: Option<u32>,
    pub sys_fan_rpm: Option<u32>,
    pub ram_usage_pct: f32,
    pub ram_used_mb: f32,
    pub ram_total_mb: f32,
    pub ram_freq_mhz: Option<f32>,
    pub gpu: Option<GpuTelemetry>,
    pub battery: BatterySnapshot,
    pub wifi_down_kbps: f32,
    pub wifi_up_kbps: f32,
    pub eth_down_kbps: f32,
    pub eth_up_kbps: f32,
    pub total_power_watts: Option<f32>,
    pub active_refresh_hz: Option<u32>,
    pub source_tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StorageDeviceInfo {
    pub model: String,
    pub media_type: String,
    pub interface_type: String,
    pub size_gb: f64,
    pub health_status: String,
    pub firmware: String,
    pub temperature_c: Option<f32>,
    pub wear_pct: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryStickInfo {
    pub manufacturer: String,
    pub part_number: String,
    pub capacity_gb: f64,
    pub speed_mhz: u32,
    pub locator: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: String,
    pub driver_version: String,
    pub pnp_id: String,
    pub vram_mb: Option<u32>,
    pub is_discrete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SystemInfo {
    pub manufacturer: String,
    pub model: String,
    pub motherboard_vendor: String,
    pub motherboard_product: String,
    pub motherboard_version: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub os_caption: String,
    pub os_version: String,
    pub os_build: String,
    pub cpu_name: String,
    pub cpu_cores: u32,
    pub cpu_threads: u32,
    pub cpu_base_mhz: u32,
    pub cpu_max_mhz: u32,
    pub gpus: Vec<GpuInfo>,
    pub memory: Vec<MemoryStickInfo>,
    pub total_memory_gb: f64,
    pub storage: Vec<StorageDeviceInfo>,
    pub active_power_plan: String,
    pub display_resolution: String,
    pub display_refresh_hz: Option<u32>,
    pub display_max_refresh_hz: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerPlanInfo {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

/// IPC-friendly snapshot of a scenario profile (keeps `rustsense-core` independent of `rustsense-profiles`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfilePayload {
    pub name: String,
    pub description: String,
    pub performance_mode: PerformanceMode,
    pub fan_mode: FanMode,
    pub cpu_fan_pct: u8,
    pub gpu_fan_pct: u8,
    pub audio_mode: AudioMode,
    pub display_power_saver: bool,
    pub win_key_enabled: bool,
    pub backlight_30s: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AccentTheme {
    #[default]
    Crimson,
    Amber,
    Slate,
}

impl AccentTheme {
    pub const ALL: [AccentTheme; 3] = [Self::Crimson, Self::Amber, Self::Slate];

    pub fn label(self) -> &'static str {
        match self {
            Self::Crimson => "Nitro Red",
            Self::Amber => "Amber",
            Self::Slate => "Slate Blue",
        }
    }

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Crimson => (217, 56, 41),
            Self::Amber => (224, 148, 34),
            Self::Slate => (72, 138, 224),
        }
    }
}

pub const CURRENT_CONFIG_VERSION: u32 = 2;

fn default_true() -> bool {
    true
}

fn default_splash_ms() -> u32 {
    900
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub config_version: u32,
    pub launch_at_startup: bool,
    pub minimize_to_tray: bool,
    pub start_minimized: bool,
    #[serde(default = "default_true")]
    pub auto_start_service: bool,
    #[serde(default = "default_true")]
    pub startup_splash_enabled: bool,
    #[serde(default = "default_splash_ms")]
    pub startup_splash_ms: u32,
    #[serde(default = "default_true")]
    pub restore_monitoring_state: bool,
    #[serde(default)]
    pub last_active_tab: u8,
    pub temperature_unit: TemperatureUnit,
    pub sampling_interval_ms: u64,
    pub compact_mode: bool,
    pub accent_theme: AccentTheme,
    pub log_level: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            config_version: CURRENT_CONFIG_VERSION,
            launch_at_startup: false,
            minimize_to_tray: true,
            start_minimized: false,
            auto_start_service: true,
            startup_splash_enabled: true,
            startup_splash_ms: default_splash_ms(),
            restore_monitoring_state: true,
            last_active_tab: 0,
            temperature_unit: TemperatureUnit::Celsius,
            sampling_interval_ms: 1000,
            compact_mode: false,
            accent_theme: AccentTheme::Crimson,
            log_level: "info".to_string(),
        }
    }
}

impl AppSettings {
    pub fn default_path() -> std::path::PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            std::path::PathBuf::from(appdata)
                .join("RustSense")
                .join("settings.json")
        } else {
            std::path::PathBuf::from("settings.json")
        }
    }

    /// Loads user settings and safely migrates legacy configs with an automatic backup.
    pub fn load() -> Self {
        let path = Self::default_path();
        Self::load_from(&path)
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(mut cfg) = serde_json::from_str::<Self>(&raw) else {
            // Preserve unreadable config before falling back to safe defaults
            let bak = path.with_extension("corrupt.bak.json");
            let _ = std::fs::write(&bak, &raw);
            return Self::default();
        };
        cfg.sampling_interval_ms = cfg.sampling_interval_ms.clamp(500, 10_000);
        cfg.startup_splash_ms = cfg.startup_splash_ms.clamp(300, 3000);
        if cfg.config_version < CURRENT_CONFIG_VERSION {
            let bak = path.with_extension(format!("v{}.bak.json", cfg.config_version));
            let _ = std::fs::write(&bak, &raw);
            cfg.config_version = CURRENT_CONFIG_VERSION;
            let _ = cfg.save_to(path);
        }
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::default_path())
    }

    pub fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut to_save = self.clone();
        to_save.config_version = CURRENT_CONFIG_VERSION;
        let json = serde_json::to_string_pretty(&to_save)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, json)
    }
}

/// Explicit reliability state for an individual sensor reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SensorValidity {
    Available,
    Stale,
    #[default]
    Unavailable,
    Unsupported,
    Error,
}

impl SensorValidity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "Live",
            Self::Stale => "Stale",
            Self::Unavailable => "N/A",
            Self::Unsupported => "Unsupported",
            Self::Error => "Error",
        }
    }
}

/// Compact fixed-size telemetry point (~60 bytes) for up to 1 hour (3,600 samples)
/// of bounded history with minimal RAM (~216 KB max).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct TelemetryPoint {
    pub timestamp_ms: u64,
    pub cpu_temp_c: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub sys_temp_c: Option<f32>,
    pub cpu_usage_pct: f32,
    pub gpu_usage_pct: Option<f32>,
    pub ram_usage_pct: f32,
    pub cpu_fan_rpm: Option<u32>,
    pub gpu_fan_rpm: Option<u32>,
    pub cpu_clock_mhz: Option<f32>,
    pub gpu_clock_mhz: Option<f32>,
    pub gpu_power_w: Option<f32>,
    pub wifi_down_kbps: f32,
    pub wifi_up_kbps: f32,
    pub eth_down_kbps: f32,
    pub eth_up_kbps: f32,
}

impl TelemetryPoint {
    pub fn from_snapshot(s: &TelemetrySnapshot) -> Self {
        Self {
            timestamp_ms: s.timestamp_ms,
            cpu_temp_c: s.cpu_temp_c,
            gpu_temp_c: s.gpu.as_ref().and_then(|g| g.temperature_c),
            sys_temp_c: s.sys_temp_c,
            cpu_usage_pct: s.cpu_usage_pct,
            gpu_usage_pct: s.gpu.as_ref().and_then(|g| g.usage_pct),
            ram_usage_pct: s.ram_usage_pct,
            cpu_fan_rpm: s.cpu_fan_rpm,
            gpu_fan_rpm: s.gpu_fan_rpm,
            cpu_clock_mhz: s.cpu_freq_mhz,
            gpu_clock_mhz: s.gpu.as_ref().and_then(|g| g.clock_mhz.map(|c| c as f32)),
            gpu_power_w: s.gpu.as_ref().and_then(|g| g.power_watts),
            wifi_down_kbps: s.wifi_down_kbps,
            wifi_up_kbps: s.wifi_up_kbps,
            eth_down_kbps: s.eth_down_kbps,
            eth_up_kbps: s.eth_up_kbps,
        }
    }
}

/// Service telemetry sampling policy mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SamplingMode {
    #[default]
    Normal,
    ActiveControl,
    Background,
    Minimized,
}

impl SamplingMode {
    pub fn interval_ms(self, configured_ms: u64) -> u64 {
        match self {
            Self::Normal => configured_ms.clamp(500, 10_000),
            Self::ActiveControl => 500,
            Self::Background => 5000,
            Self::Minimized => 5000,
        }
    }
}

/// Returns current UNIX epoch time in milliseconds without external crates.
pub fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_migrate_v0_with_backup() {
        let dir = std::env::temp_dir().join(format!("rustsense_mig_{}", now_epoch_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("settings.json");
        let legacy = r#"{
            "launch_at_startup": true,
            "minimize_to_tray": false,
            "start_minimized": true,
            "temperature_unit": "Fahrenheit",
            "sampling_interval_ms": 2000,
            "compact_mode": false,
            "accent_theme": "Amber",
            "log_level": "warn"
        }"#;
        std::fs::write(&cfg_path, legacy).unwrap();

        let migrated = AppSettings::load_from(&cfg_path);
        assert_eq!(migrated.config_version, CURRENT_CONFIG_VERSION);
        assert!(migrated.launch_at_startup);
        assert!(!migrated.minimize_to_tray);
        assert!(migrated.start_minimized);
        assert_eq!(migrated.temperature_unit, TemperatureUnit::Fahrenheit);
        assert_eq!(migrated.sampling_interval_ms, 2000);
        assert_eq!(migrated.accent_theme, AccentTheme::Amber);
        assert_eq!(migrated.log_level, "warn");
        assert!(migrated.auto_start_service);
        assert!(migrated.startup_splash_enabled);
        assert_eq!(migrated.startup_splash_ms, 900);
        assert!(dir.join("settings.v0.bak.json").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_migrate_v1_to_v2_with_backup() {
        let dir = std::env::temp_dir().join(format!("rustsense_mig12_{}", now_epoch_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("settings.json");
        let v1 = r#"{
            "config_version": 1,
            "launch_at_startup": false,
            "minimize_to_tray": true,
            "start_minimized": false,
            "temperature_unit": "Celsius",
            "sampling_interval_ms": 1000,
            "compact_mode": false,
            "accent_theme": "Crimson",
            "log_level": "info"
        }"#;
        std::fs::write(&cfg_path, v1).unwrap();

        let migrated = AppSettings::load_from(&cfg_path);
        assert_eq!(migrated.config_version, 2);
        assert!(migrated.auto_start_service);
        assert!(migrated.restore_monitoring_state);
        assert!(dir.join("settings.v1.bak.json").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
