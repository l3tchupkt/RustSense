use std::sync::atomic::Ordering;
use std::time::Duration;

use egui::{CornerRadius, Margin, RichText, Stroke, Vec2};
use egui_plot::{Legend, Line, Plot, PlotPoints};
use rustsense_core::{AudioMode, FanMode, PerformanceMode, TemperatureUnit};
use rustsense_fan::default_curves;
use rustsense_monitor::run_health_checkup;
use rustsense_telemetry::TelemetryHistory;

use crate::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_GREEN, ACCENT_RED, ACCENT_RED_SOFT,
    BG_ELEVATED, BG_SIDEBAR, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::worker::{BackendWorker, SharedState, WorkerCommand};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Dashboard,
    Fans,
    Power,
    Device,
    System,
    Capabilities,
}

impl Tab {
    const ALL: [Tab; 6] = [
        Tab::Dashboard,
        Tab::Fans,
        Tab::Power,
        Tab::Device,
        Tab::System,
        Tab::Capabilities,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Dashboard => "Dashboard",
            Tab::Fans => "Fan Control",
            Tab::Power => "Power & Perf",
            Tab::Device => "Device & Audio",
            Tab::System => "System Info",
            Tab::Capabilities => "Capabilities",
        }
    }
}

pub struct RustSenseApp {
    worker: BackendWorker,
    active_tab: Tab,
    temp_unit: TemperatureUnit,
    selected_curve: usize,
    cpu_slider: u8,
    gpu_slider: u8,
    sampling_ms: u64,
    checkup_results: Vec<rustsense_monitor::HealthCheckItem>,
    export_notice: Option<String>,
}

impl RustSenseApp {
    pub fn new(cc: &eframe::CreationContext<'_>, use_mock: bool) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        Self {
            worker: BackendWorker::spawn(use_mock),
            active_tab: Tab::Dashboard,
            temp_unit: TemperatureUnit::Celsius,
            selected_curve: 1,
            cpu_slider: 50,
            gpu_slider: 50,
            sampling_ms: 1000,
            checkup_results: Vec::new(),
            export_notice: None,
        }
    }
}

impl eframe::App for RustSenseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Low-overhead periodic repaint aligned with sampling cadence (no busy-wait)
        ctx.request_repaint_after(Duration::from_millis(self.sampling_ms.clamp(500, 2000)));

        let snap = self.worker.shared.lock().map(|s| s.clone()).ok();
        let Some(state) = snap else {
            return;
        };

        // Left navigation sidebar
        egui::SidePanel::left("rustsense_nav")
            .resizable(false)
            .exact_width(214.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 24.0), egui::Sense::hover());
                    ui.painter().rect_filled(dot_rect, CornerRadius::same(4), ACCENT_RED);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("RUSTSENSE").size(19.0).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new("by l3tchupkt").size(11.0).color(TEXT_MUTED));
                    });
                });
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(10.0);

                for tab in Tab::ALL {
                    let active = self.active_tab == tab;
                    let fill = if active { ACCENT_RED_SOFT } else { egui::Color32::TRANSPARENT };
                    let stroke = if active {
                        Stroke::new(1.0_f32, ACCENT_RED)
                    } else {
                        Stroke::NONE
                    };
                    let txt_col = if active { TEXT_PRIMARY } else { TEXT_MUTED };
                    let btn = egui::Button::new(RichText::new(tab.label()).size(14.0).strong().color(txt_col))
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(ui.available_width(), 38.0));
                    if ui.add(btn).clicked() {
                        self.active_tab = tab;
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("v{} • {}", env!("CARGO_PKG_VERSION"), if state.is_mock { "MOCK" } else { "LIVE" }))
                            .size(11.0)
                            .color(if state.is_mock { ACCENT_AMBER } else { ACCENT_GREEN }),
                    );
                    ui.label(RichText::new(&state.capabilities.model_name).size(11.5).strong().color(TEXT_PRIMARY));
                    ui.separator();
                });
            });

        // Bottom status bar
        egui::TopBottomPanel::bottom("rustsense_status")
            .exact_height(30.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(16, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(err) = &state.last_error {
                        ui.label(RichText::new(format!("Error: {err}")).size(11.5).color(ACCENT_RED));
                    } else {
                        ui.label(RichText::new(&state.last_status).size(11.5).color(TEXT_MUTED));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let source = state
                            .latest
                            .as_ref()
                            .map(|t| t.source_tag.as_str())
                            .unwrap_or("offline");
                        ui.label(RichText::new(format!("source: {source}")).size(11.0).color(TEXT_MUTED));
                    });
                });
            });

        // Main content area
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                ui.add_space(6.0);
                match self.active_tab {
                    Tab::Dashboard => self.render_dashboard(ui, &state),
                    Tab::Fans => self.render_fans(ui, &state),
                    Tab::Power => self.render_power(ui, &state),
                    Tab::Device => self.render_device(ui, &state),
                    Tab::System => self.render_system(ui, &state),
                    Tab::Capabilities => self.render_capabilities(ui, &state),
                }
                ui.add_space(16.0);
            });
        });
    }
}

impl RustSenseApp {
    fn render_dashboard(&mut self, ui: &mut egui::Ui, state: &SharedState) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading(RichText::new("Dashboard").size(24.0).strong());
                ui.label(
                    RichText::new("Real-time thermal, utilization, fan, and power telemetry")
                        .color(TEXT_MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Export CSV").clicked() {
                    let mut h = TelemetryHistory::new(300);
                    for s in &state.history {
                        h.push(s.clone());
                    }
                    let path = std::env::temp_dir().join("rustsense_telemetry.csv");
                    match std::fs::write(&path, h.export_csv()) {
                        Ok(()) => self.export_notice = Some(format!("Saved {}", path.display())),
                        Err(e) => self.export_notice = Some(format!("Export failed: {e}")),
                    }
                }
                let unit_lbl = if self.temp_unit == TemperatureUnit::Celsius { "°C" } else { "°F" };
                if ui.button(unit_lbl).clicked() {
                    self.temp_unit = match self.temp_unit {
                        TemperatureUnit::Celsius => TemperatureUnit::Fahrenheit,
                        TemperatureUnit::Fahrenheit => TemperatureUnit::Celsius,
                    };
                }
                if let Some(note) = &self.export_notice {
                    ui.label(RichText::new(note).size(11.0).color(ACCENT_GREEN));
                }
            });
        });

        ui.add_space(8.0);

        // Quick Scenario Profile bar
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("SCENARIO PROFILE").size(11.5).strong().color(TEXT_MUTED));
                ui.add_space(12.0);
                for p in &state.profiles.profiles {
                    let selected = state.profiles.active == p.name;
                    let btn = egui::Button::new(RichText::new(&p.name).strong())
                        .fill(if selected { ACCENT_RED } else { BG_ELEVATED })
                        .corner_radius(CornerRadius::same(7));
                    if ui.add(btn).clicked() {
                        self.worker.send(WorkerCommand::ApplyProfile(p.name.clone()));
                    }
                }
                if let Some(latest) = &state.latest {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ac = if latest.battery.ac_online { "AC Online" } else { "On Battery" };
                        let pct = latest.battery.percent.map(|p| format!("{p}%")).unwrap_or_else(|| "—".into());
                        ui.label(RichText::new(format!("{ac}  •  Battery {pct}")).size(12.5).color(TEXT_PRIMARY));
                    });
                }
            });
        });

        ui.add_space(10.0);

        let latest = state.latest.as_ref();
        let cpu_temp = latest.and_then(|t| t.cpu_temp_c);
        let gpu_temp = latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.temperature_c);
        let cpu_usage = latest.map(|t| t.cpu_usage_pct).unwrap_or(0.0);
        let gpu_usage = latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.usage_pct).unwrap_or(0.0);
        let ram_pct = latest.map(|t| t.ram_usage_pct).unwrap_or(0.0);
        let cpu_rpm = latest.and_then(|t| t.cpu_fan_rpm);
        let gpu_rpm = latest.and_then(|t| t.gpu_fan_rpm);
        let power_w = latest.and_then(|t| t.total_power_watts);

        // Top KPI grid (3 columns × 2 rows)
        ui.columns(3, |cols| {
            theme::metric_card(
                &mut cols[0],
                "CPU Temperature",
                &cpu_temp.map(|t| self.temp_unit.format(t)).unwrap_or_else(|| "—".into()),
                &format!(
                    "{:.0}% load • {}",
                    cpu_usage,
                    latest
                        .and_then(|t| t.cpu_freq_mhz)
                        .map(|f| format!("{f:.0} MHz"))
                        .unwrap_or_else(|| "—".into())
                ),
                cpu_temp.map(theme::temp_color).unwrap_or(TEXT_MUTED),
                Some(cpu_temp.unwrap_or(0.0) / 100.0),
            );
            theme::metric_card(
                &mut cols[1],
                "GPU Temperature",
                &gpu_temp.map(|t| self.temp_unit.format(t)).unwrap_or_else(|| "—".into()),
                &format!(
                    "{:.0}% load • {}",
                    gpu_usage,
                    latest
                        .and_then(|t| t.gpu.as_ref())
                        .and_then(|g| g.vram_used_mb.zip(g.vram_total_mb))
                        .map(|(u, tot)| format!("{u}/{tot} MiB"))
                        .unwrap_or_else(|| "—".into())
                ),
                gpu_temp.map(theme::temp_color).unwrap_or(TEXT_MUTED),
                Some(gpu_temp.unwrap_or(0.0) / 100.0),
            );
            theme::metric_card(
                &mut cols[2],
                "Memory (RAM)",
                &format!("{ram_pct:.1}%"),
                &format!(
                    "{:.1} / {:.1} GB{}",
                    latest.map(|t| t.ram_used_mb / 1024.0).unwrap_or(0.0),
                    latest.map(|t| t.ram_total_mb / 1024.0).unwrap_or(0.0),
                    latest
                        .and_then(|t| t.ram_freq_mhz)
                        .map(|f| format!(" • {f:.0} MHz"))
                        .unwrap_or_default()
                ),
                ACCENT_BLUE,
                Some(ram_pct / 100.0),
            );
        });

        ui.add_space(6.0);

        ui.columns(3, |cols| {
            theme::metric_card(
                &mut cols[0],
                "CPU Fan Speed",
                &cpu_rpm.map(|r| format!("{r} RPM")).unwrap_or_else(|| "—".into()),
                &format!("Mode: {}", state.fan_state.mode.label()),
                ACCENT_RED,
                cpu_rpm.map(|r| r as f32 / 6000.0),
            );
            theme::metric_card(
                &mut cols[1],
                "GPU Fan Speed",
                &gpu_rpm.map(|r| format!("{r} RPM")).unwrap_or_else(|| "—".into()),
                &format!("Mode: {}", state.fan_state.mode.label()),
                ACCENT_BLUE,
                gpu_rpm.map(|r| r as f32 / 6000.0),
            );
            theme::metric_card(
                &mut cols[2],
                "GPU Power & Display",
                &power_w.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "—".into()),
                &format!(
                    "Refresh: {} • SYS: {}",
                    latest
                        .and_then(|t| t.active_refresh_hz)
                        .map(|h| format!("{h} Hz"))
                        .unwrap_or_else(|| "—".into()),
                    latest
                        .and_then(|t| t.sys_temp_c)
                        .map(|s| self.temp_unit.format(s))
                        .unwrap_or_else(|| "—".into())
                ),
                ACCENT_AMBER,
                power_w.map(|w| w / 100.0),
            );
        });

        ui.add_space(10.0);

        // Live history plots
        ui.columns(2, |cols| {
            theme::card_frame().show(&mut cols[0], |ui| {
                ui.label(
                    RichText::new(format!("Thermal History ({})", self.temp_unit.suffix()))
                        .size(13.5)
                        .strong(),
                );
                let cpu_pts: PlotPoints = state
                    .history
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| s.cpu_temp_c.map(|t| [i as f64, self.temp_unit.convert(t) as f64]))
                    .collect();
                let gpu_pts: PlotPoints = state
                    .history
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| {
                        s.gpu
                            .as_ref()
                            .and_then(|g| g.temperature_c)
                            .map(|t| [i as f64, self.temp_unit.convert(t) as f64])
                    })
                    .collect();
                let min_y = if self.temp_unit == TemperatureUnit::Celsius { 30.0 } else { 85.0 };
                let max_y = if self.temp_unit == TemperatureUnit::Celsius { 100.0 } else { 215.0 };
                Plot::new("temp_plot")
                    .height(210.0)
                    .include_y(min_y)
                    .include_y(max_y)
                    .legend(Legend::default())
                    .show_axes([false, true])
                    .show(ui, |plot_ui| {
                        plot_ui.line(Line::new(cpu_pts).name("CPU").color(ACCENT_RED).width(2.0_f32));
                        plot_ui.line(Line::new(gpu_pts).name("GPU").color(ACCENT_BLUE).width(2.0_f32));
                    });
            });

            theme::card_frame().show(&mut cols[1], |ui| {
                ui.label(RichText::new("Utilization History (%)").size(13.5).strong());
                let cpu_u: PlotPoints = state
                    .history
                    .iter()
                    .enumerate()
                    .map(|(i, s)| [i as f64, s.cpu_usage_pct as f64])
                    .collect();
                let gpu_u: PlotPoints = state
                    .history
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| s.gpu.as_ref().and_then(|g| g.usage_pct).map(|u| [i as f64, u as f64]))
                    .collect();
                let ram_u: PlotPoints = state
                    .history
                    .iter()
                    .enumerate()
                    .map(|(i, s)| [i as f64, s.ram_usage_pct as f64])
                    .collect();
                Plot::new("util_plot")
                    .height(210.0)
                    .include_y(0.0)
                    .include_y(100.0)
                    .legend(Legend::default())
                    .show_axes([false, true])
                    .show(ui, |plot_ui| {
                        plot_ui.line(Line::new(cpu_u).name("CPU").color(ACCENT_RED).width(2.0_f32));
                        plot_ui.line(Line::new(gpu_u).name("GPU").color(ACCENT_BLUE).width(2.0_f32));
                        plot_ui.line(Line::new(ram_u).name("RAM").color(ACCENT_GREEN).width(1.6_f32));
                    });
            });
        });
    }

    fn render_fans(&mut self, ui: &mut egui::Ui, state: &SharedState) {
        ui.heading(RichText::new("Fan Control").size(24.0).strong());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Thermal safety clamping active (min 30%, emergency override at 92°C CPU / 86°C GPU)").color(TEXT_MUTED));
            theme::status_badge(ui, state.capabilities.fan_control);
        });
        ui.add_space(10.0);

        if state.fan_state.emergency_override_active {
            egui::Frame::new()
                .fill(ACCENT_RED_SOFT)
                .stroke(Stroke::new(1.0_f32, ACCENT_RED))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.label(RichText::new("EMERGENCY THERMAL OVERRIDE ACTIVE — fans forced to Max until temperatures recover.").strong().color(ACCENT_RED));
                });
            ui.add_space(8.0);
        }

        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Fan Mode:").strong());
                for mode in [FanMode::Auto, FanMode::Max, FanMode::Custom] {
                    let active = state.fan_state.mode == mode;
                    let btn = egui::Button::new(RichText::new(mode.label()).strong())
                        .fill(if active { ACCENT_RED } else { BG_ELEVATED })
                        .corner_radius(CornerRadius::same(7));
                    if ui.add(btn).clicked() {
                        self.worker.send(WorkerCommand::SetFanMode(mode));
                    }
                }
            });

            ui.add_space(12.0);
            let cpu_rpm = state.latest.as_ref().and_then(|t| t.cpu_fan_rpm);
            let gpu_rpm = state.latest.as_ref().and_then(|t| t.gpu_fan_rpm);

            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("CPU Fan: {}", cpu_rpm.map(|r| format!("{r} RPM")).unwrap_or_else(|| "—".into()))).size(15.0).strong());
                ui.add(egui::Slider::new(&mut self.cpu_slider, 30..=100).suffix("%"));
                if ui.button("Apply CPU").clicked() {
                    self.worker.send(WorkerCommand::SetCustomFan {
                        fan_name: "CPU".into(),
                        auto: false,
                        speed_pct: self.cpu_slider,
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("GPU Fan: {}", gpu_rpm.map(|r| format!("{r} RPM")).unwrap_or_else(|| "—".into()))).size(15.0).strong());
                ui.add(egui::Slider::new(&mut self.gpu_slider, 30..=100).suffix("%"));
                if ui.button("Apply GPU").clicked() {
                    self.worker.send(WorkerCommand::SetCustomFan {
                        fan_name: "GPU".into(),
                        auto: false,
                        speed_pct: self.gpu_slider,
                    });
                }
            });
        });

        ui.add_space(10.0);

        let curves = default_curves();
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Reference Fan Curves").size(14.5).strong());
                for (idx, c) in curves.iter().enumerate() {
                    if ui.selectable_label(self.selected_curve == idx, &c.name).clicked() {
                        self.selected_curve = idx;
                    }
                }
            });
            let c = &curves[self.selected_curve.min(curves.len() - 1)];
            let pts: PlotPoints = c.points.iter().map(|p| [p.temp_c as f64, p.speed_pct as f64]).collect();
            Plot::new("fan_curve_plot")
                .height(220.0)
                .include_x(30.0)
                .include_x(100.0)
                .include_y(0.0)
                .include_y(100.0)
                .show(ui, |plot_ui| {
                    plot_ui.line(Line::new(pts).name(&c.name).color(ACCENT_RED).width(2.5_f32));
                });
        });
    }

    fn render_power(&mut self, ui: &mut egui::Ui, state: &SharedState) {
        ui.heading(RichText::new("Performance & Power").size(24.0).strong());
        ui.label(RichText::new("Power plans, battery health, and adaptive display refresh").color(TEXT_MUTED));
        ui.add_space(10.0);

        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Performance Mode (Windows Power Plan mapping)").size(14.0).strong());
                theme::status_badge(ui, state.capabilities.performance_profiles);
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for mode in PerformanceMode::ALL {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(mode.label()).strong())
                                .fill(BG_ELEVATED)
                                .min_size(Vec2::new(112.0, 36.0)),
                        )
                        .on_hover_text(mode.description())
                        .clicked()
                    {
                        self.worker.send(WorkerCommand::SetPerformanceMode(mode));
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Installed Power Plans:").strong());
                if ui.small_button("Refresh").clicked() {
                    self.worker.send(WorkerCommand::RefreshPlans);
                }
            });
            for plan in &state.power_plans {
                ui.horizontal(|ui| {
                    let lbl = if plan.active {
                        RichText::new(format!("● {}", plan.name)).strong().color(ACCENT_GREEN)
                    } else {
                        RichText::new(format!("○ {}", plan.name)).color(TEXT_PRIMARY)
                    };
                    if ui.selectable_label(plan.active, lbl).clicked() && !plan.active {
                        self.worker.send(WorkerCommand::SetPowerPlan(plan.guid.clone()));
                    }
                });
            }
        });

        ui.add_space(10.0);

        ui.columns(2, |cols| {
            theme::card_frame().show(&mut cols[0], |ui| {
                ui.label(RichText::new("Battery Telemetry & Health").size(14.0).strong());
                let batt = state.latest.as_ref().map(|t| &t.battery);
                let pct = batt.and_then(|b| b.percent).map(|p| format!("{p}%")).unwrap_or_else(|| "—".into());
                let ac = batt.map(|b| if b.ac_online { "AC Plugged In" } else { "Discharging on Battery" }).unwrap_or("—");
                ui.label(RichText::new(pct).size(28.0).strong().color(ACCENT_GREEN));
                ui.label(RichText::new(ac).color(TEXT_MUTED));
                ui.add_space(6.0);
                let full = state.battery_full_mwh.map(|v| format!("{v} mWh")).unwrap_or_else(|| "—".into());
                let design = state.battery_design_mwh.map(|v| format!("{v} mWh")).unwrap_or_else(|| "Unavailable".into());
                let cycles = state.battery_cycles.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
                ui.label(format!("Full Charge Capacity: {full}"));
                ui.label(format!("Design Capacity: {design}"));
                ui.label(format!("Cycle Count: {cycles}"));
            });

            theme::card_frame().show(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Display Power Saver").size(14.0).strong());
                    theme::status_badge(ui, state.capabilities.display_power_saver);
                });
                ui.label(RichText::new("Automatically switches the 165 Hz panel to 60 Hz on battery power.").color(TEXT_MUTED));
                ui.add_space(8.0);
                let mut dps = state.toggles.display_power_saver.unwrap_or(false);
                if ui.checkbox(&mut dps, "Enable Display Power Saver (Auto 60/165 Hz)").changed() {
                    self.worker.send(WorkerCommand::SetDisplayPowerSaver(dps));
                }
                let refresh = state
                    .latest
                    .as_ref()
                    .and_then(|t| t.active_refresh_hz)
                    .map(|h| format!("{h} Hz"))
                    .unwrap_or_else(|| "—".into());
                ui.label(format!("Current Refresh Rate: {refresh}"));
            });
        });
    }

    fn render_device(&mut self, ui: &mut egui::Ui, state: &SharedState) {
        ui.heading(RichText::new("Device & Audio Controls").size(24.0).strong());
        ui.label(RichText::new("Controls verified on Acer Nitro ANV15-52; unsupported features remain locked").color(TEXT_MUTED));
        ui.add_space(10.0);

        ui.columns(2, |cols| {
            theme::card_frame().show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("DTS Audio Mode").size(14.0).strong());
                    theme::status_badge(ui, state.capabilities.audio_modes);
                });
                ui.add_space(6.0);
                let cur = state.toggles.sound_mode.unwrap_or(AudioMode::Automatic);
                ui.horizontal_wrapped(|ui| {
                    for mode in AudioMode::ALL {
                        let active = cur == mode;
                        let btn = egui::Button::new(mode.label())
                            .fill(if active { ACCENT_RED } else { BG_ELEVATED });
                        if ui.add(btn).clicked() {
                            self.worker.send(WorkerCommand::SetSoundMode(mode));
                        }
                    }
                });
            });

            theme::card_frame().show(&mut cols[1], |ui| {
                ui.label(RichText::new("Keyboard & System Toggles").size(14.0).strong());
                ui.add_space(6.0);

                let mut bl30 = state.toggles.backlight_30s.unwrap_or(false);
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut bl30, "Backlight off after 30 seconds").changed() {
                        self.worker.send(WorkerCommand::SetBacklight30s(bl30));
                    }
                    theme::status_badge(ui, state.capabilities.backlight_30s_timeout);
                });

                let mut win_key = state.toggles.win_key_enabled.unwrap_or(true);
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut win_key, "Windows Key Enabled").changed() {
                        self.worker.send(WorkerCommand::SetWinKey(win_key));
                    }
                    theme::status_badge(ui, state.capabilities.win_key_lock);
                });

                let mut sticky = state.toggles.sticky_key.unwrap_or(false);
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut sticky, "Sticky Keys").changed() {
                        self.worker.send(WorkerCommand::SetStickyKey(sticky));
                    }
                    theme::status_badge(ui, state.capabilities.sticky_key_control);
                });
            });
        });

        ui.add_space(10.0);

        theme::card_frame().show(ui, |ui| {
            ui.label(RichText::new("Hardware Feature Status").size(14.0).strong());
            ui.add_space(6.0);
            egui::Grid::new("hw_feature_grid").num_columns(3).spacing([24.0, 8.0]).show(ui, |ui| {
                ui.label("GPU Overclocking");
                theme::status_badge(ui, state.capabilities.gpu_overclocking);
                ui.label(RichText::new("RTX 5050 Laptop GPU not listed in Nitro ANV15-52 OC table").color(TEXT_MUTED));
                ui.end_row();

                ui.label("LCD Overdrive");
                theme::status_badge(ui, state.capabilities.lcd_overdrive);
                ui.label(RichText::new("Disabled in system firmware / registry").color(TEXT_MUTED));
                ui.end_row();

                ui.label("Keyboard Lighting");
                theme::status_badge(ui, state.capabilities.keyboard_lighting);
                ui.label(
                    RichText::new(format!(
                        "LED type: {:?} • color control: {} • lightbar: {:?}",
                        state.capabilities.keyboard_led_type,
                        state.capabilities.keyboard_color_control,
                        state.capabilities.lightbar_type
                    ))
                    .color(TEXT_MUTED),
                );
                ui.end_row();

                ui.label("Custom Boot Logo");
                theme::status_badge(ui, state.capabilities.custom_boot_logo);
                ui.label(
                    RichText::new(
                        state
                            .capabilities
                            .custom_boot_logo_resolution
                            .as_deref()
                            .unwrap_or("—"),
                    )
                    .color(TEXT_MUTED),
                );
                ui.end_row();
            });
        });
    }

    fn render_system(&mut self, ui: &mut egui::Ui, state: &SharedState) {
        let info = &state.system_info;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading(RichText::new("System Information").size(24.0).strong());
                ui.label(RichText::new("Cached hardware inventory (no continuous WMI polling)").color(TEXT_MUTED));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Run Device Checkup").clicked() {
                    let health_pct = match (state.battery_full_mwh, state.battery_design_mwh) {
                        (Some(f), Some(d)) if d > 0 => Some((f as f32 / d as f32) * 100.0),
                        _ => None,
                    };
                    self.checkup_results = run_health_checkup(info, health_pct, state.battery_cycles);
                }
            });
        });
        ui.add_space(10.0);

        theme::card_frame().show(ui, |ui| {
            egui::Grid::new("sysinfo_grid").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                for (k, v) in [
                    ("Model", format!("{} {}", info.manufacturer, info.model)),
                    ("Motherboard", format!("{} {} ({})", info.motherboard_vendor, info.motherboard_product, info.motherboard_version)),
                    ("BIOS", format!("{} {} ({})", info.bios_vendor, info.bios_version, info.bios_date)),
                    ("OS", format!("{} (Build {})", info.os_caption, info.os_build)),
                    ("CPU", format!("{} ({}C / {}T, {} MHz base)", info.cpu_name, info.cpu_cores, info.cpu_threads, info.cpu_base_mhz)),
                    ("Display", format!("{} @ {} Hz", info.display_resolution, info.display_refresh_hz.unwrap_or(0))),
                    ("Memory", format!("{:.1} GB ({} DIMM)", info.total_memory_gb, info.memory.len())),
                    ("Active Power Plan", info.active_power_plan.clone()),
                ] {
                    ui.label(RichText::new(k).strong().color(TEXT_MUTED));
                    ui.label(v);
                    ui.end_row();
                }
            });
        });

        ui.add_space(10.0);
        ui.columns(2, |cols| {
            theme::card_frame().show(&mut cols[0], |ui| {
                ui.label(RichText::new("Graphics Adapters").size(14.0).strong());
                for g in &info.gpus {
                    ui.separator();
                    ui.label(RichText::new(&g.name).strong());
                    ui.label(RichText::new(format!("{} • Driver {}", g.vendor, g.driver_version)).size(12.0).color(TEXT_MUTED));
                }
            });
            theme::card_frame().show(&mut cols[1], |ui| {
                ui.label(RichText::new("Storage Drives").size(14.0).strong());
                for d in &info.storage {
                    ui.separator();
                    ui.label(RichText::new(&d.model).strong());
                    ui.label(
                        RichText::new(format!("{:.0} GB • {} • {} • FW {}", d.size_gb, d.media_type, d.health_status, d.firmware))
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                }
            });
        });

        if !self.checkup_results.is_empty() {
            ui.add_space(10.0);
            theme::card_frame().show(ui, |ui| {
                ui.label(RichText::new("Device Checkup Results").size(14.0).strong());
                for item in &self.checkup_results {
                    ui.horizontal(|ui| {
                        let col = if item.status == "Good" || item.status == "Healthy" {
                            ACCENT_GREEN
                        } else {
                            ACCENT_AMBER
                        };
                        ui.label(RichText::new(&item.status).strong().color(col));
                        ui.label(RichText::new(&item.component).strong());
                        ui.label(RichText::new(&item.detail).color(TEXT_MUTED));
                    });
                }
            });
        }
    }

    fn render_capabilities(&mut self, ui: &mut egui::Ui, state: &SharedState) {
        ui.heading(RichText::new("Hardware Capabilities & Settings").size(24.0).strong());
        ui.label(RichText::new(&state.capabilities.backend_name).color(TEXT_MUTED));
        ui.add_space(10.0);

        theme::card_frame().show(ui, |ui| {
            ui.label(RichText::new("Telemetry Settings").size(14.0).strong());
            ui.horizontal(|ui| {
                ui.label("Sampling interval:");
                if ui.add(egui::Slider::new(&mut self.sampling_ms, 500..=5000).suffix(" ms")).changed() {
                    self.worker.sampling_ms.store(self.sampling_ms, Ordering::Relaxed);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Temperature unit:");
                ui.selectable_value(&mut self.temp_unit, TemperatureUnit::Celsius, "Celsius (°C)");
                ui.selectable_value(&mut self.temp_unit, TemperatureUnit::Fahrenheit, "Fahrenheit (°F)");
            });
        });

        ui.add_space(10.0);

        let c = &state.capabilities;
        theme::card_frame().show(ui, |ui| {
            ui.label(RichText::new("Verified Capability Matrix").size(14.0).strong());
            ui.add_space(6.0);
            egui::Grid::new("caps_grid").num_columns(2).spacing([28.0, 6.0]).show(ui, |ui| {
                for (name, st) in [
                    ("CPU Telemetry (temp/freq/usage)", c.telemetry_cpu),
                    ("GPU Telemetry (NVML / SysMon)", c.telemetry_gpu),
                    ("Fan RPM Telemetry", c.telemetry_fans),
                    ("Battery Telemetry", c.telemetry_battery),
                    ("Network Telemetry", c.telemetry_network),
                    ("Fan Control (Auto/Max/Custom)", c.fan_control),
                    ("Performance Profiles", c.performance_profiles),
                    ("GPU Overclocking", c.gpu_overclocking),
                    ("GPU Mode Detection/Switch", c.gpu_mode_switch),
                    ("DTS Audio Modes", c.audio_modes),
                    ("Keyboard Backlight 30s Timeout", c.backlight_30s_timeout),
                    ("Sticky Key Toggle", c.sticky_key_control),
                    ("Windows Key Lock", c.win_key_lock),
                    ("Battery Boost Status", c.battery_boost),
                    ("Display Power Saver (60/165 Hz)", c.display_power_saver),
                    ("LCD Overdrive", c.lcd_overdrive),
                    ("Custom Boot Logo", c.custom_boot_logo),
                ] {
                    ui.label(name);
                    theme::status_badge(ui, st);
                    ui.end_row();
                }
            });
            if c.ec_hid_supported {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "EC HID Version: {} • OC Capability Flag: {:?}",
                        c.ec_hid_version.as_deref().unwrap_or("?"),
                        c.ec_hid_oc_capability
                    ))
                    .size(12.0)
                    .color(TEXT_MUTED),
                );
            }
        });
    }
}
