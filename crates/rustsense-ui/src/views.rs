//! All 6 interactive, compact, hardware-focused native views + 380×420 compact mode.

use rustsense_core::{
    AccentTheme, AudioMode, FanMode, FeatureStatus, PerformanceMode, SensorValidity,
    TemperatureUnit,
};
use rustsense_fan::default_curves;

use crate::gfx::{
    FontKind, GfxContext, Rgb, TextAlign, AMBER, BG_CANVAS, BG_CONTROL, BG_CONTROL_HOVER,
    BG_PANEL, BG_SIDEBAR, BLUE, BORDER, BORDER_STRONG, GREEN, RED, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use crate::state::{
    AppState, CurveEditState, HitBox, RectF, Tab, TimeWindow, UiAction, SIDEBAR_WIDTH,
    STATUS_BAR_HEIGHT,
};

pub fn render(gfx: &mut GfxContext, state: &mut AppState, width: f32, height: f32) {
    state.hitboxes.clear();
    state.monitoring_chart_bounds = None;
    state.fan_curve_plot_bounds = None;
    let accent = Rgb::new(state.accent_rgb().0, state.accent_rgb().1, state.accent_rgb().2);

    if state.settings.compact_mode {
        render_compact(gfx, state, width, height, accent);
        return;
    }

    // Left fixed sidebar
    let sb = RectF::xywh(0.0, 0.0, SIDEBAR_WIDTH, height - STATUS_BAR_HEIGHT);
    gfx.fill_rect(sb, BG_SIDEBAR);
    gfx.draw_line(SIDEBAR_WIDTH, 0.0, SIDEBAR_WIDTH, height - STATUS_BAR_HEIGHT, BORDER, 1.0);

    gfx.fill_rect(RectF::xywh(14.0, 16.0, 3.0, 18.0), accent);
    gfx.draw_text("RUSTSENSE", RectF::xywh(24.0, 12.0, 130.0, 26.0), FontKind::Brand, TEXT_PRIMARY, TextAlign::Left);
    gfx.draw_text(
        if state.is_mock { "MOCK MODE" } else { "v0.3.0" },
        RectF::xywh(24.0, 34.0, 130.0, 14.0),
        FontKind::Tiny,
        if state.is_mock { AMBER } else { TEXT_MUTED },
        TextAlign::Left,
    );
    gfx.draw_line(14.0, 56.0, SIDEBAR_WIDTH - 14.0, 56.0, BORDER, 1.0);

    let mut ny = 68.0;
    for tab in Tab::ALL {
        let item_rect = RectF::xywh(8.0, ny, SIDEBAR_WIDTH - 16.0, 32.0);
        let active = state.active_tab == tab;
        let hovered = is_hovered(state, item_rect);
        if active {
            gfx.fill_round_rect(item_rect, 3.0, BG_CONTROL);
            gfx.fill_rect(RectF::xywh(8.0, ny + 7.0, 2.5, 18.0), accent);
        } else if hovered {
            gfx.fill_round_rect(item_rect, 3.0, BG_PANEL);
        }
        gfx.draw_text(
            tab.label(),
            RectF::xywh(20.0, ny, SIDEBAR_WIDTH - 32.0, 32.0),
            if active { FontKind::BodySemi } else { FontKind::Body },
            if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
            TextAlign::Left,
        );
        state.hitboxes.push(HitBox { rect: item_rect, action: UiAction::SelectTab(tab) });
        ny += 35.0;
    }

    let btn_compact = RectF::xywh(12.0, height - STATUS_BAR_HEIGHT - 84.0, SIDEBAR_WIDTH - 24.0, 26.0);
    draw_button(gfx, state, btn_compact, "Compact Mode", false, accent);
    state.hitboxes.push(HitBox { rect: btn_compact, action: UiAction::ToggleCompact });

    let conn_color = if state.service_connected { GREEN } else { RED };
    gfx.fill_rect(RectF::xywh(14.0, height - STATUS_BAR_HEIGHT - 44.0, 6.0, 6.0), conn_color);
    gfx.draw_text(
        if state.service_connected { "Service Online" } else { "Service Offline" },
        RectF::xywh(26.0, height - STATUS_BAR_HEIGHT - 50.0, 138.0, 18.0),
        FontKind::Tiny,
        if state.service_connected { TEXT_SECONDARY } else { RED },
        TextAlign::Left,
    );
    let model = if state.capabilities.model_name.is_empty() {
        "Unknown Hardware"
    } else {
        state.capabilities.model_name.as_str()
    };
    gfx.draw_text(
        model,
        RectF::xywh(14.0, height - STATUS_BAR_HEIGHT - 30.0, SIDEBAR_WIDTH - 24.0, 18.0),
        FontKind::Small,
        TEXT_MUTED,
        TextAlign::Left,
    );

    let content = RectF::new(SIDEBAR_WIDTH + 18.0, 14.0, width - 18.0, height - STATUS_BAR_HEIGHT - 12.0);
    match state.active_tab {
        Tab::Home => render_home(gfx, state, content, accent),
        Tab::Scenario => render_scenario(gfx, state, content, accent),
        Tab::FanControl => render_fans(gfx, state, content, accent),
        Tab::Monitoring => render_monitoring(gfx, state, content, accent),
        Tab::Settings => render_settings(gfx, state, content, accent),
        Tab::SystemInfo => render_sysinfo(gfx, state, content, accent),
    }

    // Bottom 24px status strip
    let sb_rect = RectF::xywh(0.0, height - STATUS_BAR_HEIGHT, width, STATUS_BAR_HEIGHT);
    gfx.fill_rect(sb_rect, BG_SIDEBAR);
    gfx.draw_line(0.0, height - STATUS_BAR_HEIGHT, width, height - STATUS_BAR_HEIGHT, BORDER, 1.0);
    let (status_txt, status_col) = if let Some(err) = &state.error_message {
        (err.as_str(), RED)
    } else {
        (state.status_message.as_str(), TEXT_SECONDARY)
    };
    gfx.draw_text(
        status_txt,
        RectF::xywh(12.0, height - STATUS_BAR_HEIGHT, width - 250.0, STATUS_BAR_HEIGHT),
        FontKind::Tiny,
        status_col,
        TextAlign::Left,
    );
    let validity = state.sensor_validity(state.latest.is_some());
    let right_lbl = format!(
        "{}  •  {}",
        validity.label(),
        state.latest.as_ref().map(|t| t.source_tag.as_str()).unwrap_or("offline"),
    );
    gfx.draw_text(
        &right_lbl,
        RectF::xywh(width - 240.0, height - STATUS_BAR_HEIGHT, 228.0, STATUS_BAR_HEIGHT),
        FontKind::Tiny,
        match validity {
            SensorValidity::Available => TEXT_MUTED,
            SensorValidity::Stale => AMBER,
            _ => RED,
        },
        TextAlign::Right,
    );
}

fn render_compact(gfx: &mut GfxContext, state: &mut AppState, w: f32, h: f32, accent: Rgb) {
    gfx.fill_rect(RectF::xywh(0.0, 0.0, w, 34.0), BG_SIDEBAR);
    gfx.draw_line(0.0, 34.0, w, 34.0, BORDER, 1.0);
    gfx.fill_rect(RectF::xywh(10.0, 9.0, 3.0, 16.0), accent);
    gfx.draw_text("RUSTSENSE", RectF::xywh(18.0, 5.0, 140.0, 24.0), FontKind::Brand, TEXT_PRIMARY, TextAlign::Left);
    let expand = RectF::xywh(w - 82.0, 5.0, 72.0, 24.0);
    draw_button(gfx, state, expand, "Full View", false, accent);
    state.hitboxes.push(HitBox { rect: expand, action: UiAction::ToggleCompact });

    let latest = state.latest.as_ref();
    let cpu_t = latest.and_then(|t| t.cpu_temp_c);
    let gpu_t = latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.temperature_c);
    let col_w = (w - 30.0) / 2.0;

    draw_compact_cell(gfx, 10.0, 44.0, col_w, 66.0, "CPU", &state.format_temp(cpu_t), &fmt_pct_opt(latest.map(|t| t.cpu_usage_pct)), temp_rgb(cpu_t, accent));
    draw_compact_cell(gfx, 20.0 + col_w, 44.0, col_w, 66.0, "GPU", &state.format_temp(gpu_t), &fmt_pct_opt(latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.usage_pct)), temp_rgb(gpu_t, BLUE));
    draw_compact_cell(gfx, 10.0, 118.0, col_w, 58.0, "CPU FAN", &fmt_rpm(latest.and_then(|t| t.cpu_fan_rpm)), state.fan_state.mode.label(), TEXT_PRIMARY);
    draw_compact_cell(gfx, 20.0 + col_w, 118.0, col_w, 58.0, "GPU FAN", &fmt_rpm(latest.and_then(|t| t.gpu_fan_rpm)), state.fan_state.mode.label(), TEXT_PRIMARY);
    draw_compact_cell(gfx, 10.0, 184.0, col_w, 58.0, "RAM", &latest.map(|t| format!("{:.1}%", t.ram_usage_pct)).unwrap_or_else(|| "N/A".into()), &latest.map(|t| format!("{:.1}/{:.1} GB", t.ram_used_mb/1024.0, t.ram_total_mb/1024.0)).unwrap_or_else(|| "N/A".into()), TEXT_PRIMARY);
    let batt_v = latest.and_then(|t| t.battery.percent).map(|p| format!("{p}%")).unwrap_or_else(|| "N/A".into());
    let batt_s = latest.map(|t| if t.battery.ac_online { "AC Online" } else { "Battery" }).unwrap_or("N/A");
    draw_compact_cell(gfx, 20.0 + col_w, 184.0, col_w, 58.0, "POWER", &batt_v, batt_s, GREEN);

    // Profile line
    let prof_txt = format!(
        "Profile: {}",
        if state.active_profile.is_empty() { "None" } else { state.active_profile.as_str() }
    );
    gfx.draw_text(&prof_txt, RectF::xywh(10.0, 252.0, w - 20.0, 20.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);

    // Fan mode buttons
    gfx.draw_text("FAN MODE", RectF::xywh(10.0, 278.0, 120.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let bw = (w - 32.0) / 3.0;
    for (i, m) in [FanMode::Auto, FanMode::Max, FanMode::Custom].iter().enumerate() {
        let r = RectF::xywh(10.0 + i as f32 * (bw + 6.0), 296.0, bw, 28.0);
        draw_button(gfx, state, r, m.label(), state.fan_state.mode == *m, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetFanMode(*m) });
    }

    // Quick profile row
    gfx.draw_text("SCENARIO", RectF::xywh(10.0, 336.0, 120.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let pw = (w - 32.0) / 3.0;
    for (i, p) in state.profiles.iter().take(3).enumerate() {
        let r = RectF::xywh(10.0 + i as f32 * (pw + 6.0), 354.0, pw, 26.0);
        let short = match p.name.as_str() {
            "Quiet Occasion" => "Quiet",
            other => other,
        };
        draw_button(gfx, state, r, short, state.active_profile == p.name, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ApplyProfile(p.name.clone()) });
    }

    gfx.draw_text(&state.status_message, RectF::xywh(10.0, h - 22.0, w - 20.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
}

fn render_home(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("Home", RectF::xywh(area.left, area.top, 140.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);

    // Compact secondary-metric visibility toggles in top-right header
    let mut tx = area.right - 224.0;
    for (id, lbl, on) in [
        ("ram", "RAM", state.home_secondary.ram),
        ("sys", "SYS", state.home_secondary.sys_temp),
        ("pwr", "PWR", state.home_secondary.gpu_power),
        ("batt", "BAT", state.home_secondary.battery),
    ] {
        let r = RectF::xywh(tx, area.top + 4.0, 42.0, 20.0);
        draw_button(gfx, state, r, lbl, on, BORDER_STRONG);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ToggleHomeSecondary(id) });
        tx += 46.0;
    }
    if !state.service_connected {
        let r = RectF::xywh(area.right - 104.0, area.top + 32.0, 104.0, 24.0);
        draw_button(gfx, state, r, "Reconnect", true, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ReconnectService });
    }

    let latest = state.latest.as_ref();
    let y0 = area.top + 38.0;
    let gap = 12.0;
    let dial_w = (area.width() - gap) / 2.0;
    let dial_h = 192.0;

    // Interactive CPU & GPU primary panels
    let cpu_rect = RectF::xywh(area.left, y0, dial_w, dial_h);
    let gpu_rect = RectF::xywh(area.left + dial_w + gap, y0, dial_w, dial_h);
    let cpu_hov = is_hovered(state, cpu_rect);
    let gpu_hov = is_hovered(state, gpu_rect);

    draw_hw_dial_panel(
        gfx,
        cpu_rect,
        cpu_hov,
        "CPU  ›",
        latest.and_then(|t| t.cpu_freq_mhz).map(|f| format!("{f:.0}")).as_deref(),
        "MHz",
        &state.format_temp(latest.and_then(|t| t.cpu_temp_c)),
        latest.map(|t| t.cpu_usage_pct),
        latest.and_then(|t| t.cpu_fan_rpm),
        latest.and_then(|t| t.cpu_freq_mhz.zip(t.cpu_max_freq_mhz).map(|(c, m)| (c / m.max(1.0)).clamp(0.0, 1.0))).unwrap_or(0.0),
        accent,
    );
    // Clickable sub-regions on CPU panel
    state.hitboxes.push(HitBox { rect: cpu_rect, action: UiAction::FocusMonitoring { focus: "cpu" } });
    state.hitboxes.push(HitBox { rect: RectF::xywh(cpu_rect.left + 170.0, cpu_rect.top + 36.0, 140.0, 48.0), action: UiAction::FocusMonitoring { focus: "thermal" } });
    state.hitboxes.push(HitBox { rect: RectF::xywh(cpu_rect.left + 170.0, cpu_rect.top + 132.0, 140.0, 44.0), action: UiAction::SelectTab(Tab::FanControl) });

    draw_hw_dial_panel(
        gfx,
        gpu_rect,
        gpu_hov,
        "GPU  ›",
        latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.clock_mhz).map(|c| c.to_string()).as_deref(),
        "MHz",
        &state.format_temp(latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.temperature_c)),
        latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.usage_pct),
        latest.and_then(|t| t.gpu_fan_rpm),
        latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.clock_mhz.zip(g.max_clock_mhz).map(|(c, m)| (c as f32 / m.max(1) as f32).clamp(0.0, 1.0))).unwrap_or(0.0),
        BLUE,
    );
    state.hitboxes.push(HitBox { rect: gpu_rect, action: UiAction::FocusMonitoring { focus: "gpu" } });
    state.hitboxes.push(HitBox { rect: RectF::xywh(gpu_rect.left + 170.0, gpu_rect.top + 36.0, 140.0, 48.0), action: UiAction::FocusMonitoring { focus: "thermal" } });
    state.hitboxes.push(HitBox { rect: RectF::xywh(gpu_rect.left + 170.0, gpu_rect.top + 132.0, 140.0, 44.0), action: UiAction::SelectTab(Tab::FanControl) });

    // Dynamic customizable secondary metric strip
    let mut sy = y0 + dial_h + 12.0;
    let vis_count = [
        state.home_secondary.ram,
        state.home_secondary.sys_temp,
        state.home_secondary.gpu_power,
        state.home_secondary.battery,
    ]
    .into_iter()
    .filter(|&v| v)
    .count();
    if vis_count > 0 {
        let ch = 66.0;
        let cw = (area.width() - gap * (vis_count - 1) as f32) / vis_count as f32;
        let mut cx = area.left;
        if state.home_secondary.ram {
            let rv = latest.map(|t| format!("{:.1}%", t.ram_usage_pct)).unwrap_or_else(|| "N/A".into());
            let rs = latest.map(|t| format!("{:.1} / {:.1} GB", t.ram_used_mb / 1024.0, t.ram_total_mb / 1024.0)).unwrap_or_else(|| "N/A".into());
            let r = RectF::xywh(cx, sy, cw, ch);
            draw_compact_cell(gfx, cx, sy, cw, ch, "RAM", &rv, &rs, TEXT_PRIMARY);
            state.hitboxes.push(HitBox { rect: r, action: UiAction::FocusMonitoring { focus: "ram" } });
            cx += cw + gap;
        }
        if state.home_secondary.sys_temp {
            let sv = state.format_temp(latest.and_then(|t| t.sys_temp_c));
            let r = RectF::xywh(cx, sy, cw, ch);
            draw_compact_cell(gfx, cx, sy, cw, ch, "SYSTEM TEMP", &sv, "Chassis sensor", temp_rgb(latest.and_then(|t| t.sys_temp_c), accent));
            state.hitboxes.push(HitBox { rect: r, action: UiAction::FocusMonitoring { focus: "thermal" } });
            cx += cw + gap;
        }
        if state.home_secondary.gpu_power {
            let gv = latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.power_watts).map(|w| format!("{w:.1} W")).unwrap_or_else(|| "N/A".into());
            let gs = latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.vram_used_mb.zip(g.vram_total_mb)).map(|(u, tot)| format!("{u} / {tot} MiB")).unwrap_or_else(|| "VRAM N/A".into());
            let r = RectF::xywh(cx, sy, cw, ch);
            draw_compact_cell(gfx, cx, sy, cw, ch, "GPU POWER", &gv, &gs, TEXT_PRIMARY);
            state.hitboxes.push(HitBox { rect: r, action: UiAction::FocusMonitoring { focus: "gpu" } });
            cx += cw + gap;
        }
        if state.home_secondary.battery {
            let bv = latest.and_then(|t| t.battery.percent).map(|p| format!("{p}%")).unwrap_or_else(|| "N/A".into());
            let bs = match latest {
                Some(t) => match (t.battery.ac_online, t.battery.cycle_count) {
                    (true, Some(c)) => format!("AC • {c} cycles"),
                    (false, Some(c)) => format!("Battery • {c} cycles"),
                    (true, None) => "AC Online".into(),
                    (false, None) => "Discharging".into(),
                },
                None => "N/A".into(),
            };
            let r = RectF::xywh(cx, sy, cw, ch);
            draw_compact_cell(gfx, cx, sy, cw, ch, "BATTERY", &bv, &bs, GREEN);
            state.hitboxes.push(HitBox { rect: r, action: UiAction::SelectTab(Tab::SystemInfo) });
        }
        sy += ch + 12.0;
    }

    // Quick Scenario & Fan strip
    let q_panel = RectF::xywh(area.left, sy, area.width(), 88.0);
    gfx.fill_round_rect(q_panel, 3.0, BG_PANEL);
    gfx.draw_round_rect(q_panel, 3.0, BORDER, 1.0);
    gfx.draw_text("SCENARIO", RectF::xywh(area.left + 14.0, sy + 9.0, 90.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let mut px = area.left + 14.0;
    for p in state.profiles.iter().take(4) {
        let r = RectF::xywh(px, sy + 30.0, 126.0, 26.0);
        draw_button(gfx, state, r, &p.name, state.active_profile == p.name, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ApplyProfile(p.name.clone()) });
        px += 134.0;
    }
    let fx_right = area.right - 14.0;
    gfx.draw_text("FAN CONTROL", RectF::xywh(fx_right - 228.0, sy + 9.0, 228.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    for (i, m) in [FanMode::Auto, FanMode::Max, FanMode::Custom].iter().enumerate() {
        let r = RectF::xywh(fx_right - 228.0 + i as f32 * 78.0, sy + 30.0, 72.0, 26.0);
        draw_button(gfx, state, r, m.label(), state.fan_state.mode == *m, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetFanMode(*m) });
    }
    let mode_txt = format!(
        "Active: {}   |   Fan: {}   |   Audio: {}   |   Refresh: {}",
        if state.active_profile.is_empty() { "None" } else { state.active_profile.as_str() },
        state.fan_state.mode.label(),
        state.toggles.sound_mode.map(|m| m.label()).unwrap_or("N/A"),
        latest.and_then(|t| t.active_refresh_hz).map(|h| format!("{h} Hz")).unwrap_or_else(|| "N/A".into()),
    );
    gfx.draw_text(&mode_txt, RectF::xywh(area.left + 14.0, sy + 62.0, area.width() - 28.0, 18.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);

    // Collapsible thermal trend panel
    let gy = sy + 100.0;
    let header_h = 26.0;
    if state.home_thermal_expanded && (area.bottom - gy) >= 92.0 {
        let gh = area.bottom - gy;
        let plot_box = RectF::xywh(area.left, gy, area.width(), gh);
        gfx.fill_round_rect(plot_box, 3.0, BG_PANEL);
        gfx.draw_round_rect(plot_box, 3.0, BORDER, 1.0);
        gfx.draw_text("THERMAL TREND  ▾", RectF::xywh(area.left + 14.0, gy + 5.0, 160.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
        state.hitboxes.push(HitBox { rect: RectF::xywh(area.left + 8.0, gy, 170.0, header_h), action: UiAction::ToggleHomeThermal });
        gfx.draw_text("CPU", RectF::xywh(area.right - 92.0, gy + 6.0, 34.0, 16.0), FontKind::Tiny, accent, TextAlign::Right);
        gfx.draw_text("GPU", RectF::xywh(area.right - 48.0, gy + 6.0, 34.0, 16.0), FontKind::Tiny, BLUE, TextAlign::Right);
        let inner = RectF::new(area.left + 40.0, gy + 34.0, area.right - 14.0, gy + gh - 12.0);
        draw_grid(gfx, inner, &["30°", "65°", "100°"]);
        let slice_start = state.history.len().saturating_sub(120);
        let recent = &state.history[slice_start..];
        let mut cpu_pts = recent.to_vec();
        gfx.draw_series_points(inner, &cpu_pts, 30.0, 100.0, accent, 1.6, |p| p.cpu_temp_c);
        gfx.draw_series_points(inner, &cpu_pts, 30.0, 100.0, BLUE, 1.6, |p| p.gpu_temp_c);
        cpu_pts.clear();
    } else if area.bottom - gy >= header_h {
        let bar = RectF::xywh(area.left, gy, area.width(), header_h);
        gfx.fill_round_rect(bar, 3.0, BG_PANEL);
        gfx.draw_round_rect(bar, 3.0, BORDER, 1.0);
        gfx.draw_text("THERMAL TREND  ▸  (click to expand)", RectF::xywh(area.left + 14.0, gy + 4.0, 260.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
        state.hitboxes.push(HitBox { rect: bar, action: UiAction::ToggleHomeThermal });
    }
}

fn render_scenario(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("Scenario", RectF::xywh(area.left, area.top, 200.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);
    let create_btn = RectF::xywh(area.right - 130.0, area.top + 1.0, 130.0, 26.0);
    draw_button(gfx, state, create_btn, "+ Custom Profile", false, accent);
    state.hitboxes.push(HitBox { rect: create_btn, action: UiAction::CreateCustomProfile });

    let mut y = area.top + 38.0;
    let mode_box = RectF::xywh(area.left, y, area.width(), 76.0);
    gfx.fill_round_rect(mode_box, 3.0, BG_PANEL);
    gfx.draw_round_rect(mode_box, 3.0, BORDER, 1.0);
    gfx.draw_text("PERFORMANCE MODE", RectF::xywh(area.left + 14.0, y + 10.0, 160.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    draw_badge(gfx, RectF::xywh(area.left + 145.0, y + 8.0, 82.0, 18.0), state.capabilities.performance_profiles);

    let mw = (area.width() - 28.0 - 8.0 * 4.0) / 5.0;
    for (i, mode) in PerformanceMode::ALL.iter().enumerate() {
        let r = RectF::xywh(area.left + 14.0 + i as f32 * (mw + 8.0), y + 34.0, mw, 30.0);
        draw_button(gfx, state, r, mode.label(), false, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetPerformanceMode(*mode) });
    }
    y += 90.0;

    gfx.draw_text("SAVED PROFILES (click Perf/Fan pills to customize)", RectF::xywh(area.left, y, 360.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    y += 22.0;
    for p in &state.profiles {
        let row = RectF::xywh(area.left, y, area.width(), 60.0);
        let active = state.active_profile == p.name;
        gfx.fill_round_rect(row, 3.0, BG_PANEL);
        gfx.draw_round_rect(row, 3.0, if active { accent } else { BORDER }, 1.0);
        if active {
            gfx.fill_rect(RectF::xywh(row.left, row.top + 8.0, 3.0, row.height() - 16.0), accent);
        }
        gfx.draw_text(&p.name, RectF::xywh(row.left + 14.0, row.top + 8.0, 200.0, 20.0), FontKind::BodySemi, TEXT_PRIMARY, TextAlign::Left);

        // Interactive inline Perf & Fan chips
        let perf_chip = RectF::xywh(row.left + 14.0, row.top + 32.0, 118.0, 20.0);
        draw_button(gfx, state, perf_chip, &format!("Perf: {}", p.performance_mode.label()), false, BORDER_STRONG);
        state.hitboxes.push(HitBox { rect: perf_chip, action: UiAction::CycleProfilePerf(p.name.clone()) });

        let fan_chip = RectF::xywh(row.left + 138.0, row.top + 32.0, 96.0, 20.0);
        draw_button(gfx, state, fan_chip, &format!("Fan: {}", p.fan_mode.label()), false, BORDER_STRONG);
        state.hitboxes.push(HitBox { rect: fan_chip, action: UiAction::CycleProfileFan(p.name.clone()) });

        let extra = format!("DTS: {}  •  DPS: {}", p.audio_mode.label(), if p.display_power_saver { "On" } else { "Off" });
        gfx.draw_text(&extra, RectF::xywh(row.left + 244.0, row.top + 32.0, 170.0, 20.0), FontKind::Tiny, TEXT_SECONDARY, TextAlign::Left);

        let is_preset = matches!(p.name.as_str(), "Daily Use" | "Gaming" | "Quiet Occasion");
        let apply_r = RectF::xywh(row.right - 78.0, row.top + 17.0, 66.0, 26.0);
        draw_button(gfx, state, apply_r, if active { "Active" } else { "Apply" }, active, accent);
        state.hitboxes.push(HitBox { rect: apply_r, action: UiAction::ApplyProfile(p.name.clone()) });

        let dup_r = RectF::xywh(row.right - 142.0, row.top + 17.0, 58.0, 26.0);
        draw_button(gfx, state, dup_r, "Clone", false, BORDER_STRONG);
        state.hitboxes.push(HitBox { rect: dup_r, action: UiAction::DuplicateProfile(p.name.clone()) });

        if !is_preset {
            let ren_r = RectF::xywh(row.right - 210.0, row.top + 17.0, 62.0, 26.0);
            draw_button(gfx, state, ren_r, "Rename", false, BORDER_STRONG);
            state.hitboxes.push(HitBox { rect: ren_r, action: UiAction::RenameProfile(p.name.clone()) });

            let del_r = RectF::xywh(row.right - 270.0, row.top + 17.0, 54.0, 26.0);
            draw_button(gfx, state, del_r, "Del", false, RED);
            state.hitboxes.push(HitBox { rect: del_r, action: UiAction::DeleteProfile(p.name.clone()) });
        }

        y += 66.0;
        if y + 60.0 > area.bottom - 76.0 {
            break;
        }
    }

    let py = (y + 8.0).min(area.bottom - 70.0);
    if area.bottom - py >= 56.0 {
        gfx.draw_text("WINDOWS POWER PLANS", RectF::xywh(area.left, py, 200.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
        let mut bx = area.left;
        for plan in &state.power_plans {
            let r = RectF::xywh(bx, py + 20.0, 180.0, 26.0);
            if r.right > area.right {
                break;
            }
            draw_button(gfx, state, r, &plan.name, plan.active, GREEN);
            state.hitboxes.push(HitBox { rect: r, action: UiAction::SetPowerPlan(plan.guid.clone()) });
            bx += 188.0;
        }
    }
}

fn render_fans(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("Fan Control", RectF::xywh(area.left, area.top, 160.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);
    draw_badge(gfx, RectF::xywh(area.left + 128.0, area.top + 4.0, 82.0, 18.0), state.capabilities.fan_control);
    let restore = RectF::xywh(area.right - 124.0, area.top + 1.0, 124.0, 26.0);
    draw_button(gfx, state, restore, "Restore Auto", false, GREEN);
    state.hitboxes.push(HitBox { rect: restore, action: UiAction::RestoreAutoFans });

    let mut y = area.top + 38.0;
    if state.fan_state.emergency_override_active {
        let warn = RectF::xywh(area.left, y, area.width(), 26.0);
        gfx.fill_round_rect(warn, 3.0, Rgb::new(66, 20, 20));
        gfx.draw_round_rect(warn, 3.0, RED, 1.0);
        gfx.draw_text("EMERGENCY THERMAL OVERRIDE ACTIVE — fans forced to Max (92°C CPU / 86°C GPU guard)", RectF::xywh(area.left + 12.0, y, area.width() - 24.0, 26.0), FontKind::Small, RED, TextAlign::Left);
        y += 34.0;
    }

    let top_box = RectF::xywh(area.left, y, area.width(), 124.0);
    gfx.fill_round_rect(top_box, 3.0, BG_PANEL);
    gfx.draw_round_rect(top_box, 3.0, BORDER, 1.0);

    let latest = state.latest.as_ref();
    gfx.draw_text("CPU FAN", RectF::xywh(area.left + 16.0, y + 10.0, 100.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(&fmt_rpm(latest.and_then(|t| t.cpu_fan_rpm)), RectF::xywh(area.left + 16.0, y + 26.0, 150.0, 26.0), FontKind::ValueMd, TEXT_PRIMARY, TextAlign::Left);
    gfx.draw_text("GPU FAN", RectF::xywh(area.left + 180.0, y + 10.0, 100.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(&fmt_rpm(latest.and_then(|t| t.gpu_fan_rpm)), RectF::xywh(area.left + 180.0, y + 26.0, 150.0, 26.0), FontKind::ValueMd, TEXT_PRIMARY, TextAlign::Left);

    for (i, m) in [FanMode::Auto, FanMode::Max, FanMode::Custom].iter().enumerate() {
        let r = RectF::xywh(area.right - 266.0 + i as f32 * 86.0, y + 18.0, 78.0, 28.0);
        draw_button(gfx, state, r, m.label(), state.fan_state.mode == *m, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetFanMode(*m) });
    }

    let slider_x = area.left + 120.0;
    let slider_w = (area.width() - 250.0).max(160.0);

    gfx.draw_text(&format!("CPU Target: {}%", state.cpu_slider_pct), RectF::xywh(area.left + 16.0, y + 64.0, 104.0, 20.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);
    let cpu_sl = RectF::xywh(slider_x, y + 64.0, slider_w, 20.0);
    draw_slider(gfx, cpu_sl, state.cpu_slider_pct, 30, 100, accent);
    state.hitboxes.push(HitBox { rect: cpu_sl, action: UiAction::DragCpuSlider });
    let apply_cpu = RectF::xywh(slider_x + slider_w + 12.0, y + 62.0, 96.0, 24.0);
    draw_button(gfx, state, apply_cpu, "Apply CPU", false, accent);
    state.hitboxes.push(HitBox { rect: apply_cpu, action: UiAction::ApplyCpuFan });

    gfx.draw_text(&format!("GPU Target: {}%", state.gpu_slider_pct), RectF::xywh(area.left + 16.0, y + 92.0, 104.0, 20.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);
    let gpu_sl = RectF::xywh(slider_x, y + 92.0, slider_w, 20.0);
    draw_slider(gfx, gpu_sl, state.gpu_slider_pct, 30, 100, BLUE);
    state.hitboxes.push(HitBox { rect: gpu_sl, action: UiAction::DragGpuSlider });
    let apply_gpu = RectF::xywh(slider_x + slider_w + 12.0, y + 90.0, 96.0, 24.0);
    draw_button(gfx, state, apply_gpu, "Apply GPU", false, BLUE);
    state.hitboxes.push(HitBox { rect: apply_gpu, action: UiAction::ApplyGpuFan });

    y += 136.0;

    let curve_h = (area.bottom - y).max(200.0);
    let cbox = RectF::xywh(area.left, y, area.width(), curve_h);
    gfx.fill_round_rect(cbox, 3.0, BG_PANEL);
    gfx.draw_round_rect(cbox, 3.0, BORDER, 1.0);

    gfx.draw_text("CURVE", RectF::xywh(area.left + 14.0, y + 10.0, 50.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let (badge_bg, badge_fg) = match state.curve_edit_state {
        CurveEditState::Saved => (BG_CONTROL, TEXT_SECONDARY),
        CurveEditState::Pending => (Rgb::new(56, 44, 18), AMBER),
        CurveEditState::Active => (Rgb::new(18, 48, 32), GREEN),
    };
    let badge_r = RectF::xywh(area.left + 64.0, y + 9.0, 62.0, 18.0);
    gfx.fill_round_rect(badge_r, 2.0, badge_bg);
    gfx.draw_text(state.curve_edit_state.label(), badge_r, FontKind::Tiny, badge_fg, TextAlign::Center);

    let presets = default_curves();
    for (i, c) in presets.iter().enumerate() {
        let r = RectF::xywh(area.left + 138.0 + i as f32 * 78.0, y + 8.0, 72.0, 22.0);
        draw_button(gfx, state, r, &c.name, state.curve_preset_idx == i, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SelectCurvePreset(i) });
    }

    let add_pt = RectF::xywh(area.right - 344.0, y + 8.0, 54.0, 22.0);
    draw_button(gfx, state, add_pt, "+ Pt", false, BORDER_STRONG);
    state.hitboxes.push(HitBox { rect: add_pt, action: UiAction::AddCurvePoint });
    let rem_pt = RectF::xywh(area.right - 284.0, y + 8.0, 54.0, 22.0);
    draw_button(gfx, state, rem_pt, "- Pt", false, BORDER_STRONG);
    state.hitboxes.push(HitBox { rect: rem_pt, action: UiAction::RemoveCurvePoint });
    let reset_r = RectF::xywh(area.right - 224.0, y + 8.0, 54.0, 22.0);
    draw_button(gfx, state, reset_r, "Reset", false, BORDER_STRONG);
    state.hitboxes.push(HitBox { rect: reset_r, action: UiAction::ResetCurve });
    let apply_r = RectF::xywh(area.right - 164.0, y + 8.0, 86.0, 22.0);
    draw_button(
        gfx,
        state,
        apply_r,
        if state.curve_edit_state == CurveEditState::Active { "Active" } else { "Apply Curve" },
        state.curve_edit_state == CurveEditState::Active || state.curve_edit_state == CurveEditState::Pending,
        accent,
    );
    state.hitboxes.push(HitBox { rect: apply_r, action: UiAction::ApplyActiveCurve });
    let clr_r = RectF::xywh(area.right - 72.0, y + 8.0, 58.0, 22.0);
    draw_button(gfx, state, clr_r, "Clear", false, TEXT_SECONDARY);
    state.hitboxes.push(HitBox { rect: clr_r, action: UiAction::ClearFanCurve });

    let plot = RectF::new(area.left + 44.0, y + 40.0, area.right - 20.0, y + curve_h - 46.0);
    state.fan_curve_plot_bounds = Some(plot);
    draw_grid(gfx, plot, &["0%", "50%", "100%"]);
    for temp in [30, 50, 70, 90, 100] {
        let frac = (temp as f32 - 30.0) / 70.0;
        let x = plot.left + frac * plot.width();
        gfx.draw_text(&format!("{temp}°C"), RectF::xywh(x - 18.0, plot.bottom + 2.0, 36.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Center);
    }

    // Current temperature indicator vertical line
    if let Some(cur_t) = latest.and_then(|t| t.cpu_temp_c) {
        let fx = ((cur_t - 30.0) / 70.0).clamp(0.0, 1.0);
        let lx = plot.left + fx * plot.width();
        gfx.draw_line(lx, plot.top, lx, plot.bottom, Rgb::new(82, 92, 112), 1.0);
    }

    let pts: Vec<(f32, f32)> = state
        .active_curve
        .points
        .iter()
        .map(|p| {
            let x = plot.left + ((p.temp_c - 30.0) / 70.0).clamp(0.0, 1.0) * plot.width();
            let py = plot.bottom - (p.speed_pct as f32 / 100.0).clamp(0.0, 1.0) * plot.height();
            (x, py)
        })
        .collect();
    gfx.draw_polyline(&pts, accent, 2.0);
    for (i, &(px, py)) in pts.iter().enumerate() {
        let handle = RectF::xywh(px - 6.0, py - 6.0, 12.0, 12.0);
        gfx.fill_rect(handle, BG_CANVAS);
        gfx.draw_rect(handle, accent, 1.5);
        state.hitboxes.push(HitBox {
            rect: RectF::xywh(px - 10.0, py - 10.0, 20.0, 20.0),
            action: UiAction::DragCurvePoint(i),
        });
    }

    let mut summary = String::new();
    for p in &state.active_curve.points {
        if !summary.is_empty() {
            summary.push_str("  •  ");
        }
        summary.push_str(&format!("{:.0}°C → {}%", p.temp_c, p.speed_pct));
    }
    gfx.draw_text(&summary, RectF::xywh(area.left + 14.0, y + curve_h - 24.0, area.width() - 28.0, 18.0), FontKind::Tiny, TEXT_SECONDARY, TextAlign::Left);
}

fn render_monitoring(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("Monitoring", RectF::xywh(area.left, area.top, 160.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);

    // Top controls: Time window, Zoom, Pause/Resume, Clear, Export CSV
    let mut rx = area.right - 84.0;
    let export_btn = RectF::xywh(rx, area.top + 1.0, 84.0, 24.0);
    draw_button(gfx, state, export_btn, "Export CSV", false, accent);
    state.hitboxes.push(HitBox { rect: export_btn, action: UiAction::ExportCsv });

    rx -= 58.0;
    let clr_btn = RectF::xywh(rx, area.top + 1.0, 52.0, 24.0);
    draw_button(gfx, state, clr_btn, "Clear", false, BORDER_STRONG);
    state.hitboxes.push(HitBox { rect: clr_btn, action: UiAction::ClearHistory });

    rx -= 70.0;
    let pause_btn = RectF::xywh(rx, area.top + 1.0, 64.0, 24.0);
    draw_button(gfx, state, pause_btn, if state.history_paused { "Resume" } else { "Pause" }, state.history_paused, AMBER);
    state.hitboxes.push(HitBox { rect: pause_btn, action: UiAction::TogglePauseHistory });

    rx -= 32.0;
    let z_in = RectF::xywh(rx, area.top + 1.0, 26.0, 24.0);
    draw_button(gfx, state, z_in, "+", false, BORDER_STRONG);
    state.hitboxes.push(HitBox { rect: z_in, action: UiAction::ZoomIn });

    rx -= 32.0;
    let z_out = RectF::xywh(rx, area.top + 1.0, 26.0, 24.0);
    draw_button(gfx, state, z_out, "-", false, BORDER_STRONG);
    state.hitboxes.push(HitBox { rect: z_out, action: UiAction::ZoomOut });

    for win in TimeWindow::ALL.iter().rev() {
        rx -= 40.0;
        let wr = RectF::xywh(rx, area.top + 1.0, 34.0, 24.0);
        draw_button(gfx, state, wr, win.label(), state.time_window == *win, accent);
        state.hitboxes.push(HitBox { rect: wr, action: UiAction::SelectTimeWindow(*win) });
    }

    // Metric toggle chips
    let toggles: [(&str, &str, bool, Rgb); 10] = [
        ("cpu_temp", "CPU °C", state.metrics.cpu_temp, accent),
        ("gpu_temp", "GPU °C", state.metrics.gpu_temp, BLUE),
        ("sys_temp", "SYS °C", state.metrics.sys_temp, AMBER),
        ("cpu_usage", "CPU %", state.metrics.cpu_usage, accent),
        ("gpu_usage", "GPU %", state.metrics.gpu_usage, BLUE),
        ("ram_usage", "RAM %", state.metrics.ram_usage, GREEN),
        ("cpu_rpm", "CPU RPM", state.metrics.cpu_rpm, accent),
        ("gpu_rpm", "GPU RPM", state.metrics.gpu_rpm, BLUE),
        ("cpu_clock", "CPU MHz", state.metrics.cpu_clock, accent),
        ("gpu_clock", "GPU MHz", state.metrics.gpu_clock, BLUE),
    ];
    let mut tx = area.left;
    let ty = area.top + 34.0;
    for (id, label, on, col) in toggles {
        let w = (label.len() as f32 * 6.8 + 16.0).max(56.0);
        if tx + w > area.right {
            break;
        }
        let r = RectF::xywh(tx, ty, w, 22.0);
        draw_button(gfx, state, r, label, on, col);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ToggleMetric(id) });
        tx += w + 5.0;
    }

    let chart_top = ty + 32.0;
    let chart_h = ((area.bottom - chart_top - 22.0) / 3.0).max(88.0);
    let inner_x0 = area.left + 42.0;
    let inner_x1 = area.right - 12.0;
    let full_charts_bounds = RectF::new(inner_x0, chart_top, inner_x1, chart_top + chart_h * 3.0 + 20.0);
    state.monitoring_chart_bounds = Some(full_charts_bounds);

    // Clone slice cheaply (~60B * N, bounded) — actually copy just needed window
    let visible: Vec<rustsense_core::TelemetryPoint> = state.visible_history().to_vec();

    let r1 = RectF::xywh(area.left, chart_top, area.width(), chart_h);
    draw_chart_panel(gfx, r1, &format!("TEMPERATURES ({})", state.settings.temperature_unit.suffix()), &["30°", "65°", "100°"]);
    let p1 = RectF::new(inner_x0, r1.top + 24.0, inner_x1, r1.bottom - 10.0);
    if state.metrics.cpu_temp {
        gfx.draw_series_points(p1, &visible, 30.0, 100.0, accent, 1.6, |p| p.cpu_temp_c);
    }
    if state.metrics.gpu_temp {
        gfx.draw_series_points(p1, &visible, 30.0, 100.0, BLUE, 1.6, |p| p.gpu_temp_c);
    }
    if state.metrics.sys_temp {
        gfx.draw_series_points(p1, &visible, 30.0, 100.0, AMBER, 1.5, |p| p.sys_temp_c);
    }

    let r2 = RectF::xywh(area.left, chart_top + chart_h + 10.0, area.width(), chart_h);
    draw_chart_panel(gfx, r2, "UTILIZATION (%)", &["0%", "50%", "100%"]);
    let p2 = RectF::new(inner_x0, r2.top + 24.0, inner_x1, r2.bottom - 10.0);
    if state.metrics.cpu_usage {
        gfx.draw_series_points(p2, &visible, 0.0, 100.0, accent, 1.6, |p| Some(p.cpu_usage_pct));
    }
    if state.metrics.gpu_usage {
        gfx.draw_series_points(p2, &visible, 0.0, 100.0, BLUE, 1.6, |p| p.gpu_usage_pct);
    }
    if state.metrics.ram_usage {
        gfx.draw_series_points(p2, &visible, 0.0, 100.0, GREEN, 1.5, |p| Some(p.ram_usage_pct));
    }

    let r3 = RectF::xywh(area.left, chart_top + (chart_h + 10.0) * 2.0, area.width(), chart_h);
    let show_clocks = state.metrics.cpu_clock || state.metrics.gpu_clock;
    if show_clocks {
        draw_chart_panel(gfx, r3, "CLOCKS (MHz)", &["0", "2.6G", "5.2G"]);
        let p3 = RectF::new(inner_x0, r3.top + 24.0, inner_x1, r3.bottom - 10.0);
        if state.metrics.cpu_clock {
            gfx.draw_series_points(p3, &visible, 0.0, 5200.0, accent, 1.6, |p| p.cpu_clock_mhz);
        }
        if state.metrics.gpu_clock {
            gfx.draw_series_points(p3, &visible, 0.0, 5200.0, BLUE, 1.6, |p| p.gpu_clock_mhz);
        }
    } else {
        draw_chart_panel(gfx, r3, "FAN SPEED (RPM)", &["0", "3.2k", "6.5k"]);
        let p3 = RectF::new(inner_x0, r3.top + 24.0, inner_x1, r3.bottom - 10.0);
        if state.metrics.cpu_rpm {
            gfx.draw_series_points(p3, &visible, 0.0, 6500.0, accent, 1.6, |p| p.cpu_fan_rpm.map(|r| r as f32));
        }
        if state.metrics.gpu_rpm {
            gfx.draw_series_points(p3, &visible, 0.0, 6500.0, BLUE, 1.6, |p| p.gpu_fan_rpm.map(|r| r as f32));
        }
    }

    // Hover crosshair & exact value/timestamp tooltip across all 3 charts
    if let Some((hx, hy)) = state.hover_point {
        if full_charts_bounds.contains(hx, hy) && visible.len() >= 2 {
            let frac = ((hx - inner_x0) / (inner_x1 - inner_x0).max(1.0)).clamp(0.0, 1.0);
            let idx = (frac * (visible.len() - 1) as f32).round() as usize;
            let sample = &visible[idx];
            gfx.draw_line(hx, r1.top + 22.0, hx, r1.bottom - 10.0, BORDER_STRONG, 1.0);
            gfx.draw_line(hx, r2.top + 22.0, hx, r2.bottom - 10.0, BORDER_STRONG, 1.0);
            gfx.draw_line(hx, r3.top + 22.0, hx, r3.bottom - 10.0, BORDER_STRONG, 1.0);

            let tip = format!(
                "{}  |  CPU {} / {:.0}%  |  GPU {} / {}  |  RAM {:.1}%  |  Fans {} / {}",
                format_hms(sample.timestamp_ms),
                state.format_temp(sample.cpu_temp_c),
                sample.cpu_usage_pct,
                state.format_temp(sample.gpu_temp_c),
                fmt_pct_opt(sample.gpu_usage_pct),
                sample.ram_usage_pct,
                fmt_rpm(sample.cpu_fan_rpm),
                fmt_rpm(sample.gpu_fan_rpm),
            );
            let bar = RectF::xywh(area.left, area.bottom - 18.0, area.width(), 18.0);
            gfx.fill_rect(bar, BG_CONTROL);
            gfx.draw_text(&tip, RectF::xywh(area.left + 8.0, area.bottom - 18.0, area.width() - 16.0, 18.0), FontKind::Tiny, TEXT_PRIMARY, TextAlign::Left);
        }
    }
}

fn render_settings(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("Personal Settings", RectF::xywh(area.left, area.top, 260.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);

    let gap = 12.0;
    let half = (area.width() - gap) / 2.0;
    let y = area.top + 38.0;

    let left_box = RectF::xywh(area.left, y, half, 310.0);
    gfx.fill_round_rect(left_box, 3.0, BG_PANEL);
    gfx.draw_round_rect(left_box, 3.0, BORDER, 1.0);
    gfx.draw_text("APPLICATION", RectF::xywh(left_box.left + 14.0, y + 10.0, 140.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);

    let mut ry = y + 36.0;
    draw_toggle_row(gfx, state, left_box, ry, "Launch at startup", state.settings.launch_at_startup, accent, UiAction::ToggleLaunchAtStartup); ry += 32.0;
    draw_toggle_row(gfx, state, left_box, ry, "Minimize to tray on close", state.settings.minimize_to_tray, accent, UiAction::ToggleMinimizeToTray); ry += 32.0;
    draw_toggle_row(gfx, state, left_box, ry, "Start minimized", state.settings.start_minimized, accent, UiAction::ToggleStartMinimized); ry += 32.0;
    draw_toggle_row(gfx, state, left_box, ry, "Compact mode (380×420)", state.settings.compact_mode, accent, UiAction::ToggleCompact); ry += 36.0;

    let unit_txt = if state.settings.temperature_unit == TemperatureUnit::Celsius { "Celsius (°C)" } else { "Fahrenheit (°F)" };
    draw_kv_button(gfx, state, left_box, ry, "Temperature unit", unit_txt, UiAction::ToggleTempUnit, accent); ry += 32.0;
    let iv_txt = format!("{} ms", state.settings.sampling_interval_ms);
    draw_kv_button(gfx, state, left_box, ry, "Refresh interval", &iv_txt, UiAction::CycleSamplingInterval, accent); ry += 32.0;
    let log_lvl = state.settings.log_level.clone();
    draw_kv_button(gfx, state, left_box, ry, "Log level", &log_lvl, UiAction::CycleLogLevel, accent); ry += 34.0;

    gfx.draw_text("Accent:", RectF::xywh(left_box.left + 14.0, ry, 70.0, 24.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);
    for (i, theme) in AccentTheme::ALL.iter().enumerate() {
        let r = RectF::xywh(left_box.left + 84.0 + i as f32 * 86.0, ry, 80.0, 24.0);
        let c = Rgb::new(theme.rgb().0, theme.rgb().1, theme.rgb().2);
        draw_button(gfx, state, r, theme.label(), state.settings.accent_theme == *theme, c);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetAccentTheme(*theme) });
    }

    let right_box = RectF::xywh(area.left + half + gap, y, half, 310.0);
    gfx.fill_round_rect(right_box, 3.0, BG_PANEL);
    gfx.draw_round_rect(right_box, 3.0, BORDER, 1.0);
    gfx.draw_text("DEVICE CONTROLS", RectF::xywh(right_box.left + 14.0, y + 10.0, 140.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);

    let mut dy = y + 36.0;
    draw_toggle_row(gfx, state, right_box, dy, "Backlight off after 30s", state.toggles.backlight_30s.unwrap_or(false), accent, UiAction::ToggleBacklight30s); dy += 32.0;
    draw_toggle_row(gfx, state, right_box, dy, "Windows key enabled", state.toggles.win_key_enabled.unwrap_or(true), accent, UiAction::ToggleWinKey); dy += 32.0;
    draw_toggle_row(gfx, state, right_box, dy, "Sticky keys", state.toggles.sticky_key.unwrap_or(false), accent, UiAction::ToggleStickyKey); dy += 32.0;
    draw_toggle_row(gfx, state, right_box, dy, "Display Power Saver (60/165 Hz)", state.toggles.display_power_saver.unwrap_or(false), accent, UiAction::ToggleDisplayPowerSaver); dy += 40.0;

    gfx.draw_text("DTS AUDIO MODE", RectF::xywh(right_box.left + 14.0, dy, 160.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    dy += 22.0;
    let cur_audio = state.toggles.sound_mode.unwrap_or(AudioMode::Automatic);
    let bw = (right_box.width() - 40.0) / 4.0;
    for (i, m) in AudioMode::ALL.iter().enumerate() {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let r = RectF::xywh(right_box.left + 14.0 + col * (bw + 4.0), dy + row * 30.0, bw, 24.0);
        draw_button(gfx, state, r, m.label(), cur_audio == *m, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetSoundMode(*m) });
    }
}

fn render_sysinfo(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("System Information", RectF::xywh(area.left, area.top, 260.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);
    let btn_ref = RectF::xywh(area.right - 208.0, area.top + 1.0, 92.0, 26.0);
    draw_button(gfx, state, btn_ref, "Refresh", false, accent);
    state.hitboxes.push(HitBox { rect: btn_ref, action: UiAction::RefreshMetadata });
    let btn_chk = RectF::xywh(area.right - 108.0, area.top + 1.0, 108.0, 26.0);
    draw_button(gfx, state, btn_chk, "Run Checkup", false, GREEN);
    state.hitboxes.push(HitBox { rect: btn_chk, action: UiAction::RunCheckup });

    let gap = 12.0;
    let left_w = area.width() * 0.56;
    let right_w = area.width() - left_w - gap;
    let y = area.top + 38.0;
    let info = &state.system_info;

    let hw_box = RectF::xywh(area.left, y, left_w, 324.0);
    gfx.fill_round_rect(hw_box, 3.0, BG_PANEL);
    gfx.draw_round_rect(hw_box, 3.0, BORDER, 1.0);
    gfx.draw_text("HARDWARE & FIRMWARE", RectF::xywh(hw_box.left + 14.0, y + 10.0, 200.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);

    let gpu_summary = if info.gpus.is_empty() {
        "Detecting...".to_string()
    } else {
        info.gpus.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join("  /  ")
    };
    let rows = [
        ("Model", format!("{} {}", info.manufacturer, info.model)),
        ("Motherboard", format!("{} {} ({})", info.motherboard_vendor, info.motherboard_product, info.motherboard_version)),
        ("BIOS", format!("{} {} ({})", info.bios_vendor, info.bios_version, info.bios_date)),
        ("OS", format!("{} (Build {})", info.os_caption, info.os_build)),
        ("CPU", if info.cpu_name.is_empty() { "Detecting...".into() } else { format!("{} ({}C/{}T)", info.cpu_name, info.cpu_cores, info.cpu_threads) }),
        ("GPUs", gpu_summary),
        ("Memory", if info.total_memory_gb > 0.0 { format!("{:.1} GB ({} DIMM)", info.total_memory_gb, info.memory.len()) } else { "Detecting...".into() }),
        ("Display", format!("{} @ {} Hz", info.display_resolution, info.display_refresh_hz.unwrap_or(0))),
        ("Battery", state.latest.as_ref().map(|t| format!("{}% • {} cycles • {} mWh", t.battery.percent.unwrap_or(0), t.battery.cycle_count.unwrap_or(0), t.battery.full_charge_capacity_mwh.unwrap_or(0))).unwrap_or_else(|| "N/A".into())),
        ("Power Plan", if info.active_power_plan.is_empty() { "N/A".into() } else { info.active_power_plan.clone() }),
        ("EC HID", format!("{} (ver {})", if state.capabilities.ec_hid_supported { "Supported" } else { "Absent" }, state.capabilities.ec_hid_version.as_deref().unwrap_or("—"))),
    ];
    let mut ry = y + 32.0;
    for (k, v) in rows {
        gfx.draw_text(k, RectF::xywh(hw_box.left + 14.0, ry, 92.0, 24.0), FontKind::Small, TEXT_MUTED, TextAlign::Left);
        gfx.draw_text(&v, RectF::xywh(hw_box.left + 108.0, ry, hw_box.width() - 122.0, 24.0), FontKind::Small, TEXT_PRIMARY, TextAlign::Left);
        gfx.draw_line(hw_box.left + 14.0, ry + 24.0, hw_box.right - 14.0, ry + 24.0, BORDER, 1.0);
        ry += 26.0;
    }

    let cbox = RectF::xywh(area.left + left_w + gap, y, right_w, 324.0);
    gfx.fill_round_rect(cbox, 3.0, BG_PANEL);
    gfx.draw_round_rect(cbox, 3.0, BORDER, 1.0);
    gfx.draw_text("CAPABILITIES", RectF::xywh(cbox.left + 14.0, y + 10.0, 140.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);

    let c = &state.capabilities;
    let caps_rows = [
        ("CPU Telemetry", c.telemetry_cpu),
        ("GPU Telemetry", c.telemetry_gpu),
        ("Fan RPM Telemetry", c.telemetry_fans),
        ("Fan Control", c.fan_control),
        ("Performance Modes", c.performance_profiles),
        ("DTS Audio Modes", c.audio_modes),
        ("Backlight 30s Timeout", c.backlight_30s_timeout),
        ("Display Power Saver", c.display_power_saver),
        ("GPU Mode Switch", c.gpu_mode_switch),
        ("GPU Overclocking", c.gpu_overclocking),
        ("LCD Overdrive", c.lcd_overdrive),
    ];
    let mut cy = y + 32.0;
    for (name, st) in caps_rows {
        gfx.draw_text(name, RectF::xywh(cbox.left + 14.0, cy, cbox.width() - 108.0, 22.0), FontKind::Small, TEXT_PRIMARY, TextAlign::Left);
        draw_badge(gfx, RectF::xywh(cbox.right - 92.0, cy + 2.0, 78.0, 18.0), st);
        cy += 26.0;
    }

    if !state.checkup.is_empty() {
        let chk_y = y + 336.0;
        let chk_h = (area.bottom - chk_y).max(70.0);
        let chk_box = RectF::xywh(area.left, chk_y, area.width(), chk_h);
        gfx.fill_round_rect(chk_box, 3.0, BG_PANEL);
        gfx.draw_round_rect(chk_box, 3.0, BORDER, 1.0);
        gfx.draw_text("DEVICE CHECKUP", RectF::xywh(area.left + 14.0, chk_y + 8.0, 160.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
        let mut iy = chk_y + 28.0;
        for item in &state.checkup {
            let col = if item.status == "Good" || item.status == "Healthy" { GREEN } else { AMBER };
            gfx.draw_text(&item.status, RectF::xywh(area.left + 14.0, iy, 70.0, 18.0), FontKind::Small, col, TextAlign::Left);
            gfx.draw_text(&item.component, RectF::xywh(area.left + 90.0, iy, 260.0, 18.0), FontKind::Small, TEXT_PRIMARY, TextAlign::Left);
            gfx.draw_text(&item.detail, RectF::xywh(area.left + 356.0, iy, area.width() - 370.0, 18.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);
            iy += 20.0;
            if iy + 18.0 > chk_box.bottom {
                break;
            }
        }
    }
}

fn draw_hw_dial_panel(
    gfx: &mut GfxContext,
    rect: RectF,
    hovered: bool,
    label: &str,
    clock_val: Option<&str>,
    unit: &str,
    temp_text: &str,
    usage_pct: Option<f32>,
    rpm: Option<u32>,
    dial_frac: f32,
    accent: Rgb,
) {
    gfx.fill_round_rect(rect, 3.0, BG_PANEL);
    gfx.draw_round_rect(rect, 3.0, if hovered { BORDER_STRONG } else { BORDER }, 1.0);
    gfx.draw_text(label, RectF::xywh(rect.left + 14.0, rect.top + 10.0, 120.0, 18.0), FontKind::Section, if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY }, TextAlign::Left);

    let cx = rect.left + 88.0;
    let cy = rect.top + 104.0;
    gfx.draw_arc_gauge(cx, cy, 55.0, dial_frac, BG_CONTROL, accent, 8.0);
    gfx.draw_text(clock_val.unwrap_or("N/A"), RectF::xywh(cx - 48.0, cy - 16.0, 96.0, 26.0), FontKind::ValueMd, TEXT_PRIMARY, TextAlign::Center);
    gfx.draw_text(if clock_val.is_some() { unit } else { "" }, RectF::xywh(cx - 40.0, cy + 8.0, 80.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Center);

    let rx = rect.left + 174.0;
    let rw = (rect.right - rx - 14.0).max(80.0);
    gfx.draw_text("TEMPERATURE", RectF::xywh(rx, rect.top + 36.0, rw, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(temp_text, RectF::xywh(rx, rect.top + 50.0, rw, 28.0), FontKind::ValueLg, accent, TextAlign::Left);

    gfx.draw_text("UTILIZATION", RectF::xywh(rx, rect.top + 90.0, rw, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(&fmt_pct_opt(usage_pct), RectF::xywh(rx, rect.top + 104.0, rw, 22.0), FontKind::ValueMd, TEXT_PRIMARY, TextAlign::Left);

    gfx.draw_text("FAN SPEED", RectF::xywh(rx, rect.top + 136.0, rw, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(&fmt_rpm(rpm), RectF::xywh(rx, rect.top + 150.0, rw, 20.0), FontKind::BodySemi, TEXT_PRIMARY, TextAlign::Left);
}

fn draw_compact_cell(gfx: &mut GfxContext, x: f32, y: f32, w: f32, h: f32, title: &str, value: &str, sub: &str, color: Rgb) {
    let r = RectF::xywh(x, y, w, h);
    gfx.fill_round_rect(r, 3.0, BG_PANEL);
    gfx.draw_round_rect(r, 3.0, BORDER, 1.0);
    gfx.draw_text(title, RectF::xywh(x + 11.0, y + 6.0, w - 22.0, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(value, RectF::xywh(x + 11.0, y + 19.0, w - 22.0, 24.0), FontKind::ValueMd, color, TextAlign::Left);
    gfx.draw_text(sub, RectF::xywh(x + 11.0, y + 42.0, w - 22.0, 15.0), FontKind::Tiny, TEXT_SECONDARY, TextAlign::Left);
}

fn draw_button(gfx: &mut GfxContext, state: &AppState, rect: RectF, label: &str, active: bool, accent: Rgb) {
    let hovered = is_hovered(state, rect);
    let fill = if active { accent } else if hovered { BG_CONTROL_HOVER } else { BG_CONTROL };
    let border = if active { accent } else if hovered { BORDER_STRONG } else { BORDER };
    gfx.fill_round_rect(rect, 3.0, fill);
    gfx.draw_round_rect(rect, 3.0, border, 1.0);
    gfx.draw_text(label, rect, if active { FontKind::BodySemi } else { FontKind::Small }, TEXT_PRIMARY, TextAlign::Center);
}

fn draw_toggle_row(
    gfx: &mut GfxContext,
    state: &mut AppState,
    container: RectF,
    y: f32,
    label: &str,
    enabled: bool,
    accent: Rgb,
    action: UiAction,
) {
    gfx.draw_text(label, RectF::xywh(container.left + 14.0, y, container.width() - 92.0, 24.0), FontKind::Small, TEXT_PRIMARY, TextAlign::Left);
    let btn = RectF::xywh(container.right - 68.0, y + 1.0, 54.0, 22.0);
    draw_button(gfx, state, btn, if enabled { "ON" } else { "OFF" }, enabled, accent);
    state.hitboxes.push(HitBox { rect: btn, action });
}

fn draw_kv_button(
    gfx: &mut GfxContext,
    state: &mut AppState,
    container: RectF,
    y: f32,
    label: &str,
    value: &str,
    action: UiAction,
    accent: Rgb,
) {
    gfx.draw_text(label, RectF::xywh(container.left + 14.0, y, container.width() - 140.0, 24.0), FontKind::Small, TEXT_PRIMARY, TextAlign::Left);
    let btn = RectF::xywh(container.right - 122.0, y + 1.0, 108.0, 22.0);
    draw_button(gfx, state, btn, value, false, accent);
    state.hitboxes.push(HitBox { rect: btn, action });
}

fn draw_slider(gfx: &mut GfxContext, rect: RectF, value: u8, min: u8, max: u8, accent: Rgb) {
    let frac = ((value.saturating_sub(min)) as f32 / (max.saturating_sub(min).max(1)) as f32).clamp(0.0, 1.0);
    let cy = (rect.top + rect.bottom) * 0.5;
    gfx.fill_rect(RectF::xywh(rect.left, cy - 2.0, rect.width(), 4.0), BG_CONTROL);
    gfx.fill_rect(RectF::xywh(rect.left, cy - 2.0, rect.width() * frac, 4.0), accent);
    let thumb_x = rect.left + rect.width() * frac;
    gfx.fill_rect(RectF::xywh(thumb_x - 4.0, cy - 7.0, 8.0, 14.0), TEXT_PRIMARY);
}

fn draw_badge(gfx: &mut GfxContext, rect: RectF, status: FeatureStatus) {
    let (bg, fg) = match status {
        FeatureStatus::HardwareVerified => (Rgb::new(18, 48, 32), GREEN),
        FeatureStatus::Supported => (Rgb::new(22, 38, 66), BLUE),
        FeatureStatus::SoftwareManaged => (Rgb::new(52, 42, 18), AMBER),
        FeatureStatus::Simulated => (Rgb::new(46, 28, 66), Rgb::new(192, 132, 252)),
        FeatureStatus::Unsupported => (Rgb::new(58, 22, 24), RED),
        FeatureStatus::Unknown => (BG_CONTROL, TEXT_MUTED),
    };
    gfx.fill_round_rect(rect, 2.0, bg);
    gfx.draw_text(status.label(), rect, FontKind::Tiny, fg, TextAlign::Center);
}

fn draw_chart_panel(gfx: &mut GfxContext, rect: RectF, title: &str, labels: &[&str; 3]) {
    gfx.fill_round_rect(rect, 3.0, BG_PANEL);
    gfx.draw_round_rect(rect, 3.0, BORDER, 1.0);
    gfx.draw_text(title, RectF::xywh(rect.left + 12.0, rect.top + 5.0, 220.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let inner = RectF::new(rect.left + 42.0, rect.top + 24.0, rect.right - 12.0, rect.bottom - 10.0);
    draw_grid(gfx, inner, labels);
}

fn draw_grid(gfx: &mut GfxContext, inner: RectF, labels: &[&str; 3]) {
    gfx.draw_line(inner.left, inner.top, inner.right, inner.top, BORDER, 1.0);
    let mid_y = (inner.top + inner.bottom) * 0.5;
    gfx.draw_line(inner.left, mid_y, inner.right, mid_y, BORDER, 1.0);
    gfx.draw_line(inner.left, inner.bottom, inner.right, inner.bottom, BORDER, 1.0);
    gfx.draw_text(labels[2], RectF::xywh(inner.left - 40.0, inner.top - 7.0, 36.0, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Right);
    gfx.draw_text(labels[1], RectF::xywh(inner.left - 40.0, mid_y - 7.0, 36.0, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Right);
    gfx.draw_text(labels[0], RectF::xywh(inner.left - 40.0, inner.bottom - 7.0, 36.0, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Right);
}

fn is_hovered(state: &AppState, rect: RectF) -> bool {
    state.hover_point.is_some_and(|(x, y)| rect.contains(x, y))
}

fn fmt_rpm(v: Option<u32>) -> String {
    v.map(|r| format!("{r} RPM")).unwrap_or_else(|| "N/A".into())
}

fn fmt_pct_opt(v: Option<f32>) -> String {
    v.map(|u| format!("{u:.0}%")).unwrap_or_else(|| "N/A".into())
}

fn temp_rgb(temp: Option<f32>, default_accent: Rgb) -> Rgb {
    match temp {
        Some(t) if t >= 88.0 => RED,
        Some(t) if t >= 75.0 => AMBER,
        Some(_) => default_accent,
        None => TEXT_MUTED,
    }
}

fn format_hms(epoch_ms: u64) -> String {
    let secs = (epoch_ms / 1000) % 86_400;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02} UTC")
}
