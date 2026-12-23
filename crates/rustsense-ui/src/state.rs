use rustsense_core::{
    now_epoch_ms, AccentTheme, AppSettings, AudioMode, CapabilityReport, CheckupEntry,
    DeviceToggles, FanControlState, FanCurve, FanCurvePoint, FanMode, PerformanceMode,
    PowerPlanInfo, ProfilePayload, SensorValidity, SystemInfo, TelemetryPoint, TelemetrySnapshot,
};
use rustsense_fan::default_curves;

use crate::platform::{is_launch_at_startup_enabled, volume_space_gb};

pub const DEFAULT_WIDTH: i32 = 1180;
pub const DEFAULT_HEIGHT: i32 = 700;
pub const MIN_WIDTH: i32 = 980;
pub const MIN_HEIGHT: i32 = 600;
pub const COMPACT_WIDTH: i32 = 380;
pub const COMPACT_HEIGHT: i32 = 420;
pub const TOP_BAR_HEIGHT: f32 = 42.0;
pub const RIGHT_SIDEBAR_WIDTH: f32 = 248.0;
pub const STATUS_BAR_HEIGHT: f32 = 22.0;
pub const MAX_HISTORY_SAMPLES: usize = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Scenario,
    Settings,
    Checkup,
    Monitoring,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Self::Home,
        Self::Scenario,
        Self::Settings,
        Self::Checkup,
        Self::Monitoring,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Scenario => "Scenario",
            Self::Settings => "Personal Settings",
            Self::Checkup => "Checkup",
            Self::Monitoring => "Monitoring",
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
pub enum ScenarioSubTab {
    Mode,
    FanControl,
    Advanced,
}

impl ScenarioSubTab {
    pub const ALL: [ScenarioSubTab; 3] = [Self::Mode, Self::FanControl, Self::Advanced];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mode => "Mode",
            Self::FanControl => "Fan Control",
            Self::Advanced => "Advanced Settings",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsCategory {
    Battery,
    Screen,
    Keyboard,
    System,
}

impl SettingsCategory {
    pub const ALL: [SettingsCategory; 4] =
        [Self::Battery, Self::Screen, Self::Keyboard, Self::System];

    pub fn label(self) -> &'static str {
        match self {
            Self::Battery => "Battery & Charge",
            Self::Screen => "Screen",
            Self::Keyboard => "Keyboard",
            Self::System => "System",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeWindow {
    OneMin,
    FiveMin,
    FifteenMin,
    OneHour,
}

impl TimeWindow {
    pub const ALL: [TimeWindow; 4] = [Self::OneMin, Self::FiveMin, Self::FifteenMin, Self::OneHour];

    pub fn label(self) -> &'static str {
        match self {
            Self::OneMin => "1m",
            Self::FiveMin => "5m",
            Self::FifteenMin => "15m",
            Self::OneHour => "1h",
        }
    }

    pub fn samples(self) -> usize {
        match self {
            Self::OneMin => 60,
            Self::FiveMin => 300,
            Self::FifteenMin => 900,
            Self::OneHour => 3600,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveEditState {
    Saved,
    Pending,
    Active,
}

impl CurveEditState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Saved => "Saved",
            Self::Pending => "Pending",
            Self::Active => "Active",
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
    #[allow(dead_code)]
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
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
#[allow(dead_code)]
pub enum UiAction {
    SelectTab(Tab),
    SelectScenarioSubTab(ScenarioSubTab),
    SelectSettingsCategory(SettingsCategory),
    ToggleSidebar,
    ToggleCompact,
    ToggleHomeDial,
    ApplyProfile(String),
    CycleActiveProfile,
    CreateCustomProfile,
    DuplicateProfile(String),
    CycleProfilePerf(String),
    CycleProfileFan(String),
    RenameProfile(String),
    DeleteProfile(String),
    SetPerformanceMode(PerformanceMode),
    SetPowerPlan(String),
    SetFanMode(FanMode),
    RestoreAutoFans,
    ApplyCpuFan,
    ApplyGpuFan,
    SelectCurvePreset(usize),
    AddCurvePoint,
    RemoveCurvePoint,
    ResetCurve,
    ApplyActiveCurve,
    ClearFanCurve,
    SelectTimeWindow(TimeWindow),
    TogglePauseHistory,
    ClearHistory,
    ExportCsv,
    ToggleBacklight30s,
    ToggleStickyKey,
    ToggleWinKey,
    ToggleDisplayPowerSaver,
    SetSoundMode(AudioMode),
    ToggleLaunchAtStartup,
    ToggleMinimizeToTray,
    ToggleStartMinimized,
    ToggleAutoStartService,
    ToggleStartupSplash,
    CycleSplashDuration,
    ToggleRestoreView,
    ToggleTempUnit,
    CycleSamplingInterval,
    SetAccentTheme(AccentTheme),
    CycleLogLevel,
    RunCheckup,
    CheckComponent(&'static str),
    RefreshMetadata,
    CheckUpdate,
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
    pub scenario_subtab: ScenarioSubTab,
    pub settings_cat: SettingsCategory,
    pub sidebar_collapsed: bool,
    pub home_dial_is_gpu: bool,
    pub settings: AppSettings,
    pub is_mock: bool,
    pub service_connected: bool,
    pub service_version: String,
    pub capabilities: CapabilityReport,
    pub latest: Option<TelemetrySnapshot>,
    pub history: Vec<TelemetryPoint>,
    pub history_paused: bool,
    pub time_window: TimeWindow,
    pub fan_state: FanControlState,
    pub active_curve: FanCurve,
    pub saved_curve: FanCurve,
    pub curve_preset_idx: usize,
    pub curve_edit_state: CurveEditState,
    pub cpu_slider_pct: u8,
    pub gpu_slider_pct: u8,
    pub toggles: DeviceToggles,
    pub power_plans: Vec<PowerPlanInfo>,
    pub active_profile: String,
    pub profiles: Vec<ProfilePayload>,
    pub system_info: SystemInfo,
    pub checkup: Vec<CheckupEntry>,
    pub last_check_battery: Option<String>,
    pub last_check_storage: Option<String>,
    pub last_check_ram: Option<String>,
    pub system_drive_space: Option<(f64, f64)>,
    pub update_status: String,
    pub startup_registered: bool,
    pub splash_active: bool,
    pub status_message: String,
    pub error_message: Option<String>,
    pub hover_point: Option<(f32, f32)>,
    pub monitoring_chart_bounds: Option<RectF>,
    pub fan_curve_plot_bounds: Option<RectF>,
    pub hitboxes: Vec<HitBox>,
    pub active_drag: Option<DragTarget>,
    pub next_custom_idx: u32,
}

impl AppState {
    pub fn new(settings: AppSettings, is_mock: bool, splash_active: bool) -> Self {
        let curve = default_curves()[1].clone();
        let initial_tab = if settings.restore_monitoring_state {
            Tab::from_index(settings.last_active_tab as usize)
        } else {
            Tab::Home
        };
        let startup_registered = is_launch_at_startup_enabled();
        Self {
            active_tab: initial_tab,
            scenario_subtab: ScenarioSubTab::Mode,
            settings_cat: SettingsCategory::Battery,
            sidebar_collapsed: false,
            home_dial_is_gpu: false,
            settings,
            is_mock,
            service_connected: false,
            service_version: String::new(),
            capabilities: CapabilityReport::default(),
            latest: None,
            history: Vec::with_capacity(300),
            history_paused: false,
            time_window: TimeWindow::FiveMin,
            fan_state: FanControlState::default(),
            active_curve: curve.clone(),
            saved_curve: curve,
            curve_preset_idx: 1,
            curve_edit_state: CurveEditState::Saved,
            cpu_slider_pct: 50,
            gpu_slider_pct: 50,
            toggles: DeviceToggles::default(),
            power_plans: Vec::new(),
            active_profile: String::new(),
            profiles: Vec::new(),
            system_info: SystemInfo::default(),
            checkup: Vec::new(),
            last_check_battery: None,
            last_check_storage: None,
            last_check_ram: None,
            system_drive_space: volume_space_gb("C:\\"),
            update_status: format!("Current: v{}", env!("CARGO_PKG_VERSION")),
            startup_registered,
            splash_active,
            status_message: "Connecting to RustSense service...".to_string(),
            error_message: None,
            hover_point: None,
            monitoring_chart_bounds: None,
            fan_curve_plot_bounds: None,
            hitboxes: Vec::with_capacity(128),
            active_drag: None,
            next_custom_idx: 1,
        }
    }

    pub fn push_point(&mut self, pt: TelemetryPoint) {
        if self.history_paused {
            return;
        }
        if self.history.last().map(|l| l.timestamp_ms) == Some(pt.timestamp_ms) {
            return;
        }
        if self.history.len() >= MAX_HISTORY_SAMPLES {
            self.history.remove(0);
        }
        self.history.push(pt);
    }

    pub fn visible_history(&self) -> &[TelemetryPoint] {
        let desired = self.time_window.samples();
        let len = self.history.len();
        let start = len.saturating_sub(desired);
        &self.history[start..]
    }

    #[allow(dead_code)]
    pub fn sensor_validity(&self, present: bool) -> SensorValidity {
        if !present {
            return SensorValidity::Unavailable;
        }
        let Some(latest) = &self.latest else {
            return SensorValidity::Unavailable;
        };
        if !self.service_connected {
            return SensorValidity::Stale;
        }
        let age_ms = now_epoch_ms().saturating_sub(latest.timestamp_ms);
        let stale_after = (self.settings.sampling_interval_ms * 4).max(6000);
        if age_ms > stale_after {
            SensorValidity::Stale
        } else {
            SensorValidity::Available
        }
    }

    pub fn format_temp(&self, temp_c: Option<f32>) -> String {
        match temp_c {
            Some(t) => self.settings.temperature_unit.format(t),
            None => "--".to_string(),
        }
    }

    pub fn format_temp_num(&self, temp_c: Option<f32>) -> String {
        match temp_c {
            Some(t) => format!("{:.0}", self.settings.temperature_unit.convert(t)),
            None => "--".to_string(),
        }
    }

    #[allow(dead_code)]
    pub fn active_profile_mode_label(&self) -> &str {
        self.profiles
            .iter()
            .find(|p| p.name == self.active_profile)
            .map(|p| p.performance_mode.label())
            .unwrap_or("Balanced")
    }

    pub fn active_power_plan_mode(&self) -> PerformanceMode {
        if let Some(p) = self.power_plans.iter().find(|p| p.active) {
            let n = p.name.to_lowercase();
            if n.contains("ultimate") {
                return PerformanceMode::Turbo;
            } else if n.contains("high") || n.contains("perf") {
                return PerformanceMode::Performance;
            } else if n.contains("saver") || n.contains("quiet") {
                return PerformanceMode::Quiet;
            }
        }
        self.profiles
            .iter()
            .find(|p| p.name == self.active_profile)
            .map(|p| p.performance_mode)
            .unwrap_or(PerformanceMode::Balanced)
    }

    pub fn enforce_curve_monotonic(&mut self, edited_idx: usize) {
        let len = self.active_curve.points.len();
        if len == 0 {
            return;
        }
        let i = edited_idx.min(len - 1);
        let min_t = if i > 0 {
            (self.active_curve.points[i - 1].temp_c + 3.0).min(100.0)
        } else {
            30.0
        };
        let max_t = if i + 1 < len {
            (self.active_curve.points[i + 1].temp_c - 3.0).max(min_t)
        } else {
            100.0
        };
        let pt = &mut self.active_curve.points[i];
        pt.temp_c = pt.temp_c.clamp(min_t, max_t);
        pt.speed_pct = pt.speed_pct.clamp(30, 100);
        self.curve_edit_state = CurveEditState::Pending;
    }

    pub fn add_curve_point(&mut self) {
        if self.active_curve.points.len() >= 8 {
            return;
        }
        let mut best_gap = 0.0f32;
        let mut insert_at = self.active_curve.points.len();
        let mut new_pt = FanCurvePoint {
            temp_c: 60.0,
            speed_pct: 55,
        };
        for (i, w) in self.active_curve.points.windows(2).enumerate() {
            let gap = w[1].temp_c - w[0].temp_c;
            if gap > best_gap {
                best_gap = gap;
                insert_at = i + 1;
                new_pt = FanCurvePoint {
                    temp_c: ((w[0].temp_c + w[1].temp_c) * 0.5).round(),
                    speed_pct: ((w[0].speed_pct as f32 + w[1].speed_pct as f32) * 0.5)
                        .round()
                        .clamp(30.0, 100.0) as u8,
                };
            }
        }
        if best_gap >= 6.0 {
            self.active_curve.points.insert(insert_at, new_pt);
            self.curve_edit_state = CurveEditState::Pending;
        }
    }

    pub fn remove_curve_point(&mut self) {
        if self.active_curve.points.len() <= 3 {
            return;
        }
        let mid = self.active_curve.points.len() / 2;
        self.active_curve.points.remove(mid);
        self.curve_edit_state = CurveEditState::Pending;
    }

    pub fn stamp_now(&self) -> String {
        let secs = (now_epoch_ms() / 1000) % 86_400;
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        format!("{h:02}:{m:02}:{s:02} UTC")
    }

    pub fn export_history_csv(&self) -> String {
        let mut out = String::from(
            "timestamp_ms,cpu_temp_c,gpu_temp_c,sys_temp_c,cpu_usage_pct,gpu_usage_pct,ram_usage_pct,cpu_fan_rpm,gpu_fan_rpm,cpu_clock_mhz,gpu_clock_mhz,gpu_power_w,wifi_down_kbps,wifi_up_kbps,eth_down_kbps,eth_up_kbps\n",
        );
        let fmt_f = |v: Option<f32>| v.map_or(String::new(), |x| format!("{x:.1}"));
        let fmt_u = |v: Option<u32>| v.map_or(String::new(), |x| x.to_string());
        for p in &self.history {
            out.push_str(&format!(
                "{},{},{},{},{:.1},{},{:.1},{},{},{},{},{},{:.1},{:.1},{:.1},{:.1}\n",
                p.timestamp_ms,
                fmt_f(p.cpu_temp_c),
                fmt_f(p.gpu_temp_c),
                fmt_f(p.sys_temp_c),
                p.cpu_usage_pct,
                fmt_f(p.gpu_usage_pct),
                p.ram_usage_pct,
                fmt_u(p.cpu_fan_rpm),
                fmt_u(p.gpu_fan_rpm),
                fmt_f(p.cpu_clock_mhz),
                fmt_f(p.gpu_clock_mhz),
                fmt_f(p.gpu_power_w),
                p.wifi_down_kbps,
                p.wifi_up_kbps,
                p.eth_down_kbps,
                p.eth_up_kbps,
            ));
        }
        out
    }
}
