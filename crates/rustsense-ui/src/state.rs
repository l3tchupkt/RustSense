use rustsense_core::{
    now_epoch_ms, AccentTheme, AppSettings, AudioMode, CapabilityReport, CheckupEntry,
    DeviceToggles, FanControlState, FanCurve, FanCurvePoint, FanMode, PerformanceMode,
    PowerPlanInfo, ProfilePayload, SensorValidity, SystemInfo, TelemetryPoint, TelemetrySnapshot,
};
use rustsense_fan::default_curves;

pub const DEFAULT_WIDTH: i32 = 1050;
pub const DEFAULT_HEIGHT: i32 = 680;
pub const MIN_WIDTH: i32 = 860;
pub const MIN_HEIGHT: i32 = 560;
pub const COMPACT_WIDTH: i32 = 380;
pub const COMPACT_HEIGHT: i32 = 420;
pub const SIDEBAR_WIDTH: f32 = 176.0;
pub const STATUS_BAR_HEIGHT: f32 = 24.0;
pub const MAX_HISTORY_SAMPLES: usize = 3600;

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
pub enum TimeWindow {
    OneMin,
    FiveMin,
    FifteenMin,
    OneHour,
}

impl TimeWindow {
    pub const ALL: [TimeWindow; 4] = [
        Self::OneMin,
        Self::FiveMin,
        Self::FifteenMin,
        Self::OneHour,
    ];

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeSecondaryVisibility {
    pub ram: bool,
    pub sys_temp: bool,
    pub gpu_power: bool,
    pub battery: bool,
}

impl Default for HomeSecondaryVisibility {
    fn default() -> Self {
        Self {
            ram: true,
            sys_temp: true,
            gpu_power: true,
            battery: true,
        }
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
    FocusMonitoring { focus: &'static str },
    ToggleCompact,
    ToggleHomeThermal,
    ToggleHomeSecondary(&'static str),
    ApplyProfile(String),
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
    ZoomIn,
    ZoomOut,
    TogglePauseHistory,
    ClearHistory,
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
    pub capabilities: CapabilityReport,
    pub latest: Option<TelemetrySnapshot>,
    /// Compact fixed-size points (~60 B each, capped at 3600 = 1 hour / ~216 KB).
    pub history: Vec<TelemetryPoint>,
    pub history_paused: bool,
    pub time_window: TimeWindow,
    pub zoom_divisor: usize,
    pub home_thermal_expanded: bool,
    pub home_secondary: HomeSecondaryVisibility,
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
    pub metrics: MetricVisibility,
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
    pub fn new(settings: AppSettings, is_mock: bool) -> Self {
        let curve = default_curves()[1].clone();
        Self {
            active_tab: Tab::Home,
            settings,
            is_mock,
            service_connected: false,
            service_version: String::new(),
            capabilities: CapabilityReport::default(),
            latest: None,
            history: Vec::with_capacity(300),
            history_paused: false,
            time_window: TimeWindow::FiveMin,
            zoom_divisor: 1,
            home_thermal_expanded: true,
            home_secondary: HomeSecondaryVisibility::default(),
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
            metrics: MetricVisibility::default(),
            status_message: "Connecting to RustSense service...".to_string(),
            error_message: None,
            hover_point: None,
            monitoring_chart_bounds: None,
            fan_curve_plot_bounds: None,
            hitboxes: Vec::with_capacity(96),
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
        let desired = (self.time_window.samples() / self.zoom_divisor.max(1)).max(10);
        let len = self.history.len();
        let start = len.saturating_sub(desired);
        &self.history[start..]
    }

    /// Computes explicit sensor validity state based on sample age.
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
            None => "N/A".to_string(),
        }
    }

    pub fn accent_rgb(&self) -> (u8, u8, u8) {
        self.settings.accent_theme.rgb()
    }

    /// Enforces monotonic temperature ordering (`>= 3°C` separation) and safe speed floor (`30–100%`).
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
        let mut new_pt = FanCurvePoint { temp_c: 60.0, speed_pct: 55 };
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

    pub fn export_history_csv(&self) -> String {
        let mut out = String::from(
            "timestamp_ms,cpu_temp_c,gpu_temp_c,sys_temp_c,cpu_usage_pct,gpu_usage_pct,ram_usage_pct,cpu_fan_rpm,gpu_fan_rpm,cpu_clock_mhz,gpu_clock_mhz,gpu_power_w\n",
        );
        let fmt_f = |v: Option<f32>| v.map_or(String::new(), |x| format!("{x:.1}"));
        let fmt_u = |v: Option<u32>| v.map_or(String::new(), |x| x.to_string());
        for p in &self.history {
            out.push_str(&format!(
                "{},{},{},{},{:.1},{},{:.1},{},{},{},{},{}\n",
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
            ));
        }
        out
    }
}
