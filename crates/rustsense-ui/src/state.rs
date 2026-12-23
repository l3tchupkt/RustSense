use rustsense_core::{
    AccentTheme, AppSettings, AudioMode, CapabilityReport, CheckupEntry, DeviceToggles,
    FanControlState, FanCurve, FanMode, PerformanceMode, PowerPlanInfo, ProfilePayload,
    SystemInfo, TelemetrySnapshot,
};
use rustsense_fan::default_curves;

pub const DEFAULT_WIDTH: i32 = 1050;
pub const DEFAULT_HEIGHT: i32 = 680;
pub const MIN_WIDTH: i32 = 860;
pub const MIN_HEIGHT: i32 = 560;
pub const COMPACT_WIDTH: i32 = 420;
pub const COMPACT_HEIGHT: i32 = 540;
pub const SIDEBAR_WIDTH: f32 = 176.0;
pub const STATUS_BAR_HEIGHT: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Scenario,
    FanControl,
    Monitoring,
    Settings,
    SystemInfo,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Self::Home,
        Self::Scenario,
        Self::FanControl,
        Self::Monitoring,
        Self::Settings,
        Self::SystemInfo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Scenario => "Scenario",
            Self::FanControl => "Fan Control",
            Self::Monitoring => "Monitoring",
            Self::Settings => "Personal Settings",
            Self::SystemInfo => "System Information",
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL[idx % Self::ALL.len()]
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&t| t == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetricVisibility {
    pub cpu_temp: bool,
    pub gpu_temp: bool,
    pub sys_temp: bool,
    pub cpu_usage: bool,
    pub gpu_usage: bool,
    pub ram_usage: bool,
    pub cpu_rpm: bool,
    pub gpu_rpm: bool,
    pub cpu_clock: bool,
    pub gpu_clock: bool,
}

impl Default for MetricVisibility {
    fn default() -> Self {
        Self {
            cpu_temp: true,
            gpu_temp: true,
            sys_temp: true,
            cpu_usage: true,
            gpu_usage: true,
            ram_usage: true,
            cpu_rpm: true,
            gpu_rpm: true,
            cpu_clock: false,
            gpu_clock: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
    }

    pub fn xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { left: x, top: y, right: x + w, bottom: y + h }
    }

    pub fn width(self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    SelectTab(Tab),
    ToggleCompact,
    ApplyProfile(String),
    CreateCustomProfile,
    DeleteProfile(String),
    SetPerformanceMode(PerformanceMode),
    SetPowerPlan(String),
    SetFanMode(FanMode),
    RestoreAutoFans,
    ApplyCpuFan,
    ApplyGpuFan,
    SelectCurvePreset(usize),
    ApplyActiveCurve,
    ClearFanCurve,
    ToggleMetric(&'static str),
    ExportCsv,
    ToggleBacklight30s,
    ToggleStickyKey,
    ToggleWinKey,
    ToggleDisplayPowerSaver,
    SetSoundMode(AudioMode),
    ToggleLaunchAtStartup,
    ToggleMinimizeToTray,
    ToggleStartMinimized,
    ToggleTempUnit,
    CycleSamplingInterval,
    SetAccentTheme(AccentTheme),
    CycleLogLevel,
    RunCheckup,
    RefreshMetadata,
    ReconnectService,
    DragCpuSlider,
    DragGpuSlider,
    DragCurvePoint(usize),
}

#[derive(Debug, Clone)]
pub struct HitBox {
    pub rect: RectF,
    pub action: UiAction,
}

#[derive(Debug, Clone)]
pub enum DragTarget {
    CpuSlider(RectF),
    GpuSlider(RectF),
    CurvePoint { index: usize, plot_rect: RectF },
}

pub struct AppState {
    pub active_tab: Tab,
    pub settings: AppSettings,
    pub is_mock: bool,
    pub service_connected: bool,
    pub service_version: String,
    pub service_uptime_secs: u64,
    pub capabilities: CapabilityReport,
    pub latest: Option<TelemetrySnapshot>,
    pub history: Vec<TelemetrySnapshot>,
    pub fan_state: FanControlState,
    pub active_curve: FanCurve,
    pub curve_preset_idx: usize,
    pub curve_enabled: bool,
    pub cpu_slider_pct: u8,
    pub gpu_slider_pct: u8,
    pub toggles: DeviceToggles,
    pub power_plans: Vec<PowerPlanInfo>,
    pub active_profile: String,
    pub profiles: Vec<ProfilePayload>,
    pub system_info: SystemInfo,
    pub checkup: Vec<CheckupEntry>,
    pub metrics: MetricVisibility,
    pub status_message: String,
    pub error_message: Option<String>,
    pub hover_point: Option<(f32, f32)>,
    pub hitboxes: Vec<HitBox>,
    pub active_drag: Option<DragTarget>,
    pub next_custom_idx: u32,
}

impl AppState {
    pub fn new(settings: AppSettings, is_mock: bool) -> Self {
        let curve = default_curves()[1].clone();
        Self {
            active_tab: Tab::Home,
            settings,
            is_mock,
            service_connected: false,
            service_version: String::new(),
            service_uptime_secs: 0,
            capabilities: CapabilityReport::default(),
            latest: None,
            history: Vec::with_capacity(300),
            fan_state: FanControlState::default(),
            active_curve: curve,
            curve_preset_idx: 1,
            curve_enabled: false,
            cpu_slider_pct: 50,
            gpu_slider_pct: 50,
            toggles: DeviceToggles::default(),
            power_plans: Vec::new(),
            active_profile: String::new(),
            profiles: Vec::new(),
            system_info: SystemInfo::default(),
            checkup: Vec::new(),
            metrics: MetricVisibility::default(),
            status_message: "Connecting to RustSense service...".to_string(),
            error_message: None,
            hover_point: None,
            hitboxes: Vec::with_capacity(64),
            active_drag: None,
            next_custom_idx: 1,
        }
    }

    pub fn format_temp(&self, temp_c: Option<f32>) -> String {
        match temp_c {
            Some(t) => self.settings.temperature_unit.format(t),
            None => "N/A".to_string(),
        }
    }

    pub fn accent_rgb(&self) -> (u8, u8, u8) {
        self.settings.accent_theme.rgb()
    }
}

