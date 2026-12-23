//! All 6 compact, hardware-focused native views + compact mode renderer.

use rustsense_core::{
    AccentTheme, AudioMode, FanMode, FeatureStatus, PerformanceMode, TemperatureUnit,
};
use rustsense_fan::default_curves;

use crate::gfx::{
    FontKind, GfxContext, Rgb, TextAlign, AMBER, BG_CANVAS, BG_CONTROL, BG_CONTROL_HOVER,
    BG_PANEL, BG_SIDEBAR, BLUE, BORDER, BORDER_STRONG, GREEN, RED, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use crate::state::{
    AppState, HitBox, RectF, Tab, UiAction, SIDEBAR_WIDTH, STATUS_BAR_HEIGHT,
};

pub fn render(gfx: &mut GfxContext, state: &mut AppState, width: f32, height: f32) {
    state.hitboxes.clear();
    let accent = Rgb::new(state.accent_rgb().0, state.accent_rgb().1, state.accent_rgb().2);

    if state.settings.compact_mode {
        render_compact(gfx, state, width, height, accent);
        return;
    }

    // Left fixed sidebar
    let sb = RectF::xywh(0.0, 0.0, SIDEBAR_WIDTH, height - STATUS_BAR_HEIGHT);
    gfx.fill_rect(sb, BG_SIDEBAR);
    gfx.draw_line(SIDEBAR_WIDTH, 0.0, SIDEBAR_WIDTH, height - STATUS_BAR_HEIGHT, BORDER, 1.0);

    // Brand mark (simple geometric bar + wordmark, no flashy logo)
    gfx.fill_rect(RectF::xywh(14.0, 16.0, 3.0, 18.0), accent);
    gfx.draw_text("RUSTSENSE", RectF::xywh(24.0, 12.0, 130.0, 26.0), FontKind::Brand, TEXT_PRIMARY, TextAlign::Left);
    gfx.draw_text(
        if state.is_mock { "MOCK MODE" } else { "v0.2.0" },
        RectF::xywh(24.0, 34.0, 130.0, 14.0),
        FontKind::Tiny,
        if state.is_mock { AMBER } else { TEXT_MUTED },
        TextAlign::Left,
    );

    gfx.draw_line(14.0, 56.0, SIDEBAR_WIDTH - 14.0, 56.0, BORDER, 1.0);

    // Navigation items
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

    // Bottom sidebar info + compact toggle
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

    // Main content viewport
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
        RectF::xywh(12.0, height - STATUS_BAR_HEIGHT, width - 220.0, STATUS_BAR_HEIGHT),
        FontKind::Tiny,
        status_col,
        TextAlign::Left,
    );
    let src = state.latest.as_ref().map(|t| t.source_tag.as_str()).unwrap_or("no data");
    gfx.draw_text(
        src,
        RectF::xywh(width - 210.0, height - STATUS_BAR_HEIGHT, 198.0, STATUS_BAR_HEIGHT),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Right,
    );
}

fn render_compact(gfx: &mut GfxContext, state: &mut AppState, w: f32, h: f32, accent: Rgb) {
    gfx.fill_rect(RectF::xywh(0.0, 0.0, w, 36.0), BG_SIDEBAR);
    gfx.draw_line(0.0, 36.0, w, 36.0, BORDER, 1.0);
    gfx.fill_rect(RectF::xywh(12.0, 10.0, 3.0, 16.0), accent);
    gfx.draw_text("RUSTSENSE", RectF::xywh(20.0, 6.0, 150.0, 24.0), FontKind::Brand, TEXT_PRIMARY, TextAlign::Left);
    let expand = RectF::xywh(w - 88.0, 6.0, 76.0, 24.0);
    draw_button(gfx, state, expand, "Full View", false, accent);
    state.hitboxes.push(HitBox { rect: expand, action: UiAction::ToggleCompact });

    let latest = state.latest.as_ref();
    let cpu_t = latest.and_then(|t| t.cpu_temp_c);
    let gpu_t = latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.temperature_c);
    let col_w = (w - 36.0) / 2.0;

    draw_compact_cell(gfx, 12.0, 48.0, col_w, 72.0, "CPU TEMP", &state.format_temp(cpu_t), &fmt_pct_clk(latest.map(|t| t.cpu_usage_pct), latest.and_then(|t| t.cpu_freq_mhz)), temp_rgb(cpu_t, accent));
    draw_compact_cell(gfx, 24.0 + col_w, 48.0, col_w, 72.0, "GPU TEMP", &state.format_temp(gpu_t), &fmt_pct_clk(latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.usage_pct), latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.clock_mhz.map(|c| c as f32))), temp_rgb(gpu_t, BLUE));
    draw_compact_cell(gfx, 12.0, 130.0, col_w, 66.0, "CPU FAN", &fmt_rpm(latest.and_then(|t| t.cpu_fan_rpm)), state.fan_state.mode.label(), TEXT_PRIMARY);
    draw_compact_cell(gfx, 24.0 + col_w, 130.0, col_w, 66.0, "GPU FAN", &fmt_rpm(latest.and_then(|t| t.gpu_fan_rpm)), state.fan_state.mode.label(), TEXT_PRIMARY);
    draw_compact_cell(gfx, 12.0, 206.0, col_w, 66.0, "MEMORY", &latest.map(|t| format!("{:.1}%", t.ram_usage_pct)).unwrap_or_else(|| "N/A".into()), &latest.map(|t| format!("{:.1}/{:.1} GB", t.ram_used_mb/1024.0, t.ram_total_mb/1024.0)).unwrap_or_else(|| "N/A".into()), TEXT_PRIMARY);
    let batt_v = latest.and_then(|t| t.battery.percent).map(|p| format!("{p}%")).unwrap_or_else(|| "N/A".into());
    let batt_s = latest.map(|t| if t.battery.ac_online { "AC Online" } else { "Battery" }).unwrap_or("N/A");
    draw_compact_cell(gfx, 24.0 + col_w, 206.0, col_w, 66.0, "BATTERY", &batt_v, batt_s, GREEN);

    // Quick fan & profile buttons
    gfx.draw_text("FAN MODE", RectF::xywh(12.0, 286.0, 120.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let bw = (w - 40.0) / 3.0;
    for (i, m) in [FanMode::Auto, FanMode::Max, FanMode::Custom].iter().enumerate() {
        let r = RectF::xywh(12.0 + i as f32 * (bw + 8.0), 306.0, bw, 28.0);
        draw_button(gfx, state, r, m.label(), state.fan_state.mode == *m, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetFanMode(*m) });
    }

    gfx.draw_text("SCENARIO", RectF::xywh(12.0, 348.0, 120.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let mut py = 368.0;
    for p in state.profiles.iter().take(3) {
        let r = RectF::xywh(12.0, py, w - 24.0, 28.0);
        draw_button(gfx, state, r, &p.name, state.active_profile == p.name, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ApplyProfile(p.name.clone()) });
        py += 34.0;
    }

    gfx.draw_text(
        &state.status_message,
        RectF::xywh(12.0, h - 24.0, w - 24.0, 20.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Left,
    );
}

fn render_home(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    // Header
    gfx.draw_text("Home", RectF::xywh(area.left, area.top, 200.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);
    if !state.service_connected {
        let r = RectF::xywh(area.right - 110.0, area.top + 1.0, 110.0, 26.0);
        draw_button(gfx, state, r, "Reconnect", true, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ReconnectService });
    } else {
        let ac_txt = state.latest.as_ref().map(|t| if t.battery.ac_online { "AC Plugged In" } else { "On Battery" }).unwrap_or("—");
        gfx.draw_text(ac_txt, RectF::xywh(area.right - 140.0, area.top + 4.0, 140.0, 20.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Right);
    }

    let latest = state.latest.as_ref();
    let y0 = area.top + 38.0;
    let gap = 12.0;
    let dial_w = (area.width() - gap) / 2.0;
    let dial_h = 196.0;

    // Primary CPU & GPU radial clock/temp panels (compact hardware dial inspired by NitroSense)
    let cpu_rect = RectF::xywh(area.left, y0, dial_w, dial_h);
    let gpu_rect = RectF::xywh(area.left + dial_w + gap, y0, dial_w, dial_h);
    draw_hw_dial_panel(
        gfx,
        cpu_rect,
        "CPU",
        latest.and_then(|t| t.cpu_freq_mhz).map(|f| format!("{f:.0}")).as_deref(),
        "MHz",
        &state.format_temp(latest.and_then(|t| t.cpu_temp_c)),
        latest.map(|t| t.cpu_usage_pct),
        latest.and_then(|t| t.cpu_fan_rpm),
        latest.and_then(|t| t.cpu_freq_mhz.zip(t.cpu_max_freq_mhz).map(|(c, m)| (c / m.max(1.0)).clamp(0.0, 1.0))).unwrap_or(0.0),
        accent,
    );
    draw_hw_dial_panel(
        gfx,
        gpu_rect,
        "GPU",
        latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.clock_mhz).map(|c| c.to_string()).as_deref(),
        "MHz",
        &state.format_temp(latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.temperature_c)),
        latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.usage_pct),
        latest.and_then(|t| t.gpu_fan_rpm),
        latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.clock_mhz.zip(g.max_clock_mhz).map(|(c, m)| (c as f32 / m.max(1) as f32).clamp(0.0, 1.0))).unwrap_or(0.0),
        BLUE,
    );

    // Compact 4-column metric strip (no giant cards!)
    let sy = y0 + dial_h + 12.0;
    let cw = (area.width() - gap * 3.0) / 4.0;
    let ch = 68.0;

    let ram_val = latest.map(|t| format!("{:.1}%", t.ram_usage_pct)).unwrap_or_else(|| "N/A".into());
    let ram_sub = latest.map(|t| format!("{:.1} / {:.1} GB", t.ram_used_mb / 1024.0, t.ram_total_mb / 1024.0)).unwrap_or_else(|| "N/A".into());
    draw_compact_cell(gfx, area.left, sy, cw, ch, "RAM", &ram_val, &ram_sub, TEXT_PRIMARY);

    let sys_t = state.format_temp(latest.and_then(|t| t.sys_temp_c));
    draw_compact_cell(gfx, area.left + (cw + gap), sy, cw, ch, "SYSTEM TEMP", &sys_t, "Chassis sensor", temp_rgb(latest.and_then(|t| t.sys_temp_c), accent));

    let gpu_pwr = latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.power_watts).map(|w| format!("{w:.1} W")).unwrap_or_else(|| "N/A".into());
    let vram_sub = latest.and_then(|t| t.gpu.as_ref()).and_then(|g| g.vram_used_mb.zip(g.vram_total_mb)).map(|(u, tot)| format!("{u} / {tot} MiB")).unwrap_or_else(|| "VRAM N/A".into());
    draw_compact_cell(gfx, area.left + (cw + gap) * 2.0, sy, cw, ch, "GPU POWER", &gpu_pwr, &vram_sub, TEXT_PRIMARY);

    let batt_val = latest.and_then(|t| t.battery.percent).map(|p| format!("{p}%")).unwrap_or_else(|| "N/A".into());
    let batt_sub = match latest {
        Some(t) => match (t.battery.ac_online, t.battery.cycle_count) {
            (true, Some(c)) => format!("AC • {c} cycles"),
            (false, Some(c)) => format!("Battery • {c} cycles"),
            (true, None) => "AC Online".into(),
            (false, None) => "Discharging".into(),
        },
        None => "N/A".into(),
    };
    draw_compact_cell(gfx, area.left + (cw + gap) * 3.0, sy, cw, ch, "BATTERY", &batt_val, &batt_sub, GREEN);

    // Quick Scenario & Fan control strip
    let qy = sy + ch + 14.0;
    let q_panel = RectF::xywh(area.left, qy, area.width(), 92.0);
    gfx.fill_round_rect(q_panel, 3.0, BG_PANEL);
    gfx.draw_round_rect(q_panel, 3.0, BORDER, 1.0);

    gfx.draw_text("SCENARIO", RectF::xywh(area.left + 14.0, qy + 10.0, 90.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let mut px = area.left + 14.0;
    for p in state.profiles.iter().take(4) {
        let r = RectF::xywh(px, qy + 32.0, 128.0, 28.0);
        let active = state.active_profile == p.name;
        draw_button(gfx, state, r, &p.name, active, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ApplyProfile(p.name.clone()) });
        px += 136.0;
    }

    let fx_right = area.right - 14.0;
    gfx.draw_text("FAN CONTROL", RectF::xywh(fx_right - 228.0, qy + 10.0, 228.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    for (i, m) in [FanMode::Auto, FanMode::Max, FanMode::Custom].iter().enumerate() {
        let r = RectF::xywh(fx_right - 228.0 + i as f32 * 78.0, qy + 32.0, 72.0, 28.0);
        draw_button(gfx, state, r, m.label(), state.fan_state.mode == *m, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetFanMode(*m) });
    }

    // Active status summary row
    let mode_txt = format!(
        "Active: {}   |   Fan: {}   |   Audio: {}   |   Refresh: {}",
        if state.active_profile.is_empty() { "None" } else { state.active_profile.as_str() },
        state.fan_state.mode.label(),
        state.toggles.sound_mode.map(|m| m.label()).unwrap_or("N/A"),
        latest.and_then(|t| t.active_refresh_hz).map(|h| format!("{h} Hz")).unwrap_or_else(|| "N/A".into()),
    );
    gfx.draw_text(&mode_txt, RectF::xywh(area.left + 14.0, qy + 66.0, area.width() - 28.0, 18.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);

    // Compact dual sparkline preview for recent thermal trend
    let gy = qy + 104.0;
    let gh = (area.bottom - gy).max(90.0);
    if gh >= 90.0 {
        let plot_box = RectF::xywh(area.left, gy, area.width(), gh);
        gfx.fill_round_rect(plot_box, 3.0, BG_PANEL);
        gfx.draw_round_rect(plot_box, 3.0, BORDER, 1.0);
        gfx.draw_text("THERMAL TREND", RectF::xywh(area.left + 14.0, gy + 8.0, 140.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
        gfx.draw_text("CPU", RectF::xywh(area.right - 92.0, gy + 8.0, 34.0, 16.0), FontKind::Tiny, accent, TextAlign::Right);
        gfx.draw_text("GPU", RectF::xywh(area.right - 48.0, gy + 8.0, 34.0, 16.0), FontKind::Tiny, BLUE, TextAlign::Right);
        let inner = RectF::new(area.left + 40.0, gy + 34.0, area.right - 14.0, gy + gh - 12.0);
        draw_grid(gfx, inner, 30.0, 100.0, &["30°", "65°", "100°"]);
        let cpu_s = series_from_history(&state.history, |s| s.cpu_temp_c);
        let gpu_s = series_from_history(&state.history, |s| s.gpu.as_ref().and_then(|g| g.temperature_c));
        draw_series(gfx, inner, &cpu_s, 30.0, 100.0, accent);
        draw_series(gfx, inner, &gpu_s, 30.0, 100.0, BLUE);
    }
}

fn render_scenario(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("Scenario", RectF::xywh(area.left, area.top, 200.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);
    let create_btn = RectF::xywh(area.right - 130.0, area.top + 1.0, 130.0, 26.0);
    draw_button(gfx, state, create_btn, "+ Custom Profile", false, accent);
    state.hitboxes.push(HitBox { rect: create_btn, action: UiAction::CreateCustomProfile });

    let mut y = area.top + 38.0;
    // Performance Mode row (honestly labeled OS Managed)
    let mode_box = RectF::xywh(area.left, y, area.width(), 78.0);
    gfx.fill_round_rect(mode_box, 3.0, BG_PANEL);
    gfx.draw_round_rect(mode_box, 3.0, BORDER, 1.0);
    gfx.draw_text("PERFORMANCE MODE", RectF::xywh(area.left + 14.0, y + 10.0, 160.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    draw_badge(gfx, RectF::xywh(area.left + 145.0, y + 8.0, 82.0, 18.0), state.capabilities.performance_profiles);

    let mw = (area.width() - 28.0 - 8.0 * 4.0) / 5.0;
    for (i, mode) in PerformanceMode::ALL.iter().enumerate() {
        let r = RectF::xywh(area.left + 14.0 + i as f32 * (mw + 8.0), y + 34.0, mw, 32.0);
        draw_button(gfx, state, r, mode.label(), false, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetPerformanceMode(*mode) });
    }
    y += 92.0;

    // Profile cards (compact rows, no oversized tiles)
    gfx.draw_text("SAVED PROFILES", RectF::xywh(area.left, y, 160.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    y += 22.0;
    for p in &state.profiles {
        let row = RectF::xywh(area.left, y, area.width(), 58.0);
        let active = state.active_profile == p.name;
        gfx.fill_round_rect(row, 3.0, BG_PANEL);
        gfx.draw_round_rect(row, 3.0, if active { accent } else { BORDER }, 1.0);
        if active {
            gfx.fill_rect(RectF::xywh(row.left, row.top + 8.0, 3.0, row.height() - 16.0), accent);
        }
        gfx.draw_text(&p.name, RectF::xywh(row.left + 14.0, row.top + 8.0, 220.0, 20.0), FontKind::BodySemi, TEXT_PRIMARY, TextAlign::Left);
        let meta = format!(
            "Mode: {}  •  Fan: {}  •  DTS: {}  •  WinKey: {}  •  DPS: {}",
            p.performance_mode.label(),
            p.fan_mode.label(),
            p.audio_mode.label(),
            if p.win_key_enabled { "On" } else { "Locked" },
            if p.display_power_saver { "On" } else { "Off" },
        );
        gfx.draw_text(&meta, RectF::xywh(row.left + 14.0, row.top + 30.0, row.width() - 210.0, 18.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);

        let apply_r = RectF::xywh(row.right - 164.0, row.top + 15.0, 74.0, 28.0);
        draw_button(gfx, state, apply_r, if active { "Active" } else { "Apply" }, active, accent);
        state.hitboxes.push(HitBox { rect: apply_r, action: UiAction::ApplyProfile(p.name.clone()) });

        let is_preset = matches!(p.name.as_str(), "Daily Use" | "Gaming" | "Quiet Occasion");
        if !is_preset {
            let del_r = RectF::xywh(row.right - 82.0, row.top + 15.0, 68.0, 28.0);
            draw_button(gfx, state, del_r, "Delete", false, RED);
            state.hitboxes.push(HitBox { rect: del_r, action: UiAction::DeleteProfile(p.name.clone()) });
        }
        y += 66.0;
        if y + 60.0 > area.bottom - 90.0 {
            break;
        }
    }

    // Windows power plans list
    let py = (y + 8.0).min(area.bottom - 120.0);
    if area.bottom - py >= 70.0 {
        gfx.draw_text("WINDOWS POWER PLANS", RectF::xywh(area.left, py, 200.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
        let mut bx = area.left;
        let by = py + 22.0;
        for plan in &state.power_plans {
            let r = RectF::xywh(bx, by, 180.0, 28.0);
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
        let warn = RectF::xywh(area.left, y, area.width(), 28.0);
        gfx.fill_round_rect(warn, 3.0, Rgb::new(66, 20, 20));
        gfx.draw_round_rect(warn, 3.0, RED, 1.0);
        gfx.draw_text("EMERGENCY THERMAL OVERRIDE ACTIVE — fans forced to Max (92°C CPU / 86°C GPU guard)", RectF::xywh(area.left + 12.0, y, area.width() - 24.0, 28.0), FontKind::Small, RED, TextAlign::Left);
        y += 36.0;
    }

    // RPM & Mode row
    let top_box = RectF::xywh(area.left, y, area.width(), 126.0);
    gfx.fill_round_rect(top_box, 3.0, BG_PANEL);
    gfx.draw_round_rect(top_box, 3.0, BORDER, 1.0);

    let latest = state.latest.as_ref();
    let cpu_rpm = fmt_rpm(latest.and_then(|t| t.cpu_fan_rpm));
    let gpu_rpm = fmt_rpm(latest.and_then(|t| t.gpu_fan_rpm));
    gfx.draw_text("CPU FAN", RectF::xywh(area.left + 16.0, y + 10.0, 100.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(&cpu_rpm, RectF::xywh(area.left + 16.0, y + 26.0, 150.0, 26.0), FontKind::ValueMd, TEXT_PRIMARY, TextAlign::Left);
    gfx.draw_text("GPU FAN", RectF::xywh(area.left + 180.0, y + 10.0, 100.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(&gpu_rpm, RectF::xywh(area.left + 180.0, y + 26.0, 150.0, 26.0), FontKind::ValueMd, TEXT_PRIMARY, TextAlign::Left);

    for (i, m) in [FanMode::Auto, FanMode::Max, FanMode::Custom].iter().enumerate() {
        let r = RectF::xywh(area.right - 266.0 + i as f32 * 86.0, y + 18.0, 78.0, 28.0);
        draw_button(gfx, state, r, m.label(), state.fan_state.mode == *m, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SetFanMode(*m) });
    }

    // Manual CPU & GPU duty sliders (safety floor 30%)
    let slider_x = area.left + 120.0;
    let slider_w = (area.width() - 250.0).max(160.0);

    gfx.draw_text(&format!("CPU Target: {}%", state.cpu_slider_pct), RectF::xywh(area.left + 16.0, y + 66.0, 104.0, 20.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);
    let cpu_sl = RectF::xywh(slider_x, y + 66.0, slider_w, 20.0);
    draw_slider(gfx, cpu_sl, state.cpu_slider_pct, 30, 100, accent);
    state.hitboxes.push(HitBox { rect: cpu_sl, action: UiAction::DragCpuSlider });
    let apply_cpu = RectF::xywh(slider_x + slider_w + 12.0, y + 64.0, 96.0, 24.0);
    draw_button(gfx, state, apply_cpu, "Apply CPU", false, accent);
    state.hitboxes.push(HitBox { rect: apply_cpu, action: UiAction::ApplyCpuFan });

    gfx.draw_text(&format!("GPU Target: {}%", state.gpu_slider_pct), RectF::xywh(area.left + 16.0, y + 94.0, 104.0, 20.0), FontKind::Small, TEXT_SECONDARY, TextAlign::Left);
    let gpu_sl = RectF::xywh(slider_x, y + 94.0, slider_w, 20.0);
    draw_slider(gfx, gpu_sl, state.gpu_slider_pct, 30, 100, BLUE);
    state.hitboxes.push(HitBox { rect: gpu_sl, action: UiAction::DragGpuSlider });
    let apply_gpu = RectF::xywh(slider_x + slider_w + 12.0, y + 92.0, 96.0, 24.0);
    draw_button(gfx, state, apply_gpu, "Apply GPU", false, BLUE);
    state.hitboxes.push(HitBox { rect: apply_gpu, action: UiAction::ApplyGpuFan });

    y += 140.0;

    // Editable Fan Curve panel (compact interactive Direct2D plot)
    let curve_h = (area.bottom - y).max(200.0);
    let cbox = RectF::xywh(area.left, y, area.width(), curve_h);
    gfx.fill_round_rect(cbox, 3.0, BG_PANEL);
    gfx.draw_round_rect(cbox, 3.0, BORDER, 1.0);

    gfx.draw_text("FAN CURVE (drag points to edit)", RectF::xywh(area.left + 14.0, y + 10.0, 220.0, 18.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let presets = default_curves();
    for (i, c) in presets.iter().enumerate() {
        let r = RectF::xywh(area.left + 230.0 + i as f32 * 82.0, y + 8.0, 76.0, 22.0);
        draw_button(gfx, state, r, &c.name, state.curve_preset_idx == i, accent);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::SelectCurvePreset(i) });
    }
    let btn_curve_apply = RectF::xywh(area.right - 206.0, y + 8.0, 96.0, 22.0);
    draw_button(gfx, state, btn_curve_apply, if state.curve_enabled { "Curve Active" } else { "Apply Curve" }, state.curve_enabled, accent);
    state.hitboxes.push(HitBox { rect: btn_curve_apply, action: UiAction::ApplyActiveCurve });
    let btn_curve_clear = RectF::xywh(area.right - 102.0, y + 8.0, 88.0, 22.0);
    draw_button(gfx, state, btn_curve_clear, "Clear", false, TEXT_SECONDARY);
    state.hitboxes.push(HitBox { rect: btn_curve_clear, action: UiAction::ClearFanCurve });

    let plot = RectF::new(area.left + 44.0, y + 40.0, area.right - 20.0, y + curve_h - 46.0);
    draw_grid(gfx, plot, 0.0, 100.0, &["0%", "50%", "100%"]);
    // Temperature X labels
    for temp in [30, 50, 70, 90, 100] {
        let frac = (temp as f32 - 30.0) / 70.0;
        let x = plot.left + frac * plot.width();
        gfx.draw_text(&format!("{temp}°C"), RectF::xywh(x - 18.0, plot.bottom + 2.0, 36.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Center);
    }

    // Draw curve polyline & draggable point handles
    let pts: Vec<(f32, f32)> = state
        .active_curve
        .points
        .iter()
        .map(|p| {
            let x = plot.left + ((p.temp_c - 30.0) / 70.0).clamp(0.0, 1.0) * plot.width();
            let y = plot.bottom - (p.speed_pct as f32 / 100.0).clamp(0.0, 1.0) * plot.height();
            (x, y)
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

    // Compact numeric point table below plot
    let mut summary = String::new();
    for p in &state.active_curve.points {
        if !summary.is_empty() {
            summary.push_str("   •   ");
        }
        summary.push_str(&format!("{:.0}°C → {}%", p.temp_c, p.speed_pct));
    }
    gfx.draw_text(&summary, RectF::xywh(area.left + 14.0, y + curve_h - 24.0, area.width() - 28.0, 18.0), FontKind::Tiny, TEXT_SECONDARY, TextAlign::Left);
}

fn render_monitoring(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("Monitoring", RectF::xywh(area.left, area.top, 200.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);
    let export_btn = RectF::xywh(area.right - 104.0, area.top + 1.0, 104.0, 26.0);
    draw_button(gfx, state, export_btn, "Export CSV", false, accent);
    state.hitboxes.push(HitBox { rect: export_btn, action: UiAction::ExportCsv });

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
        let w = (label.len() as f32 * 6.8 + 18.0).max(58.0);
        if tx + w > area.right {
            break;
        }
        let r = RectF::xywh(tx, ty, w, 22.0);
        draw_button(gfx, state, r, label, on, col);
        state.hitboxes.push(HitBox { rect: r, action: UiAction::ToggleMetric(id) });
        tx += w + 6.0;
    }

    let chart_top = ty + 32.0;
    let chart_h = ((area.bottom - chart_top - 24.0) / 3.0).max(90.0);

    // Chart 1: Temperatures
    let r1 = RectF::xywh(area.left, chart_top, area.width(), chart_h);
    draw_chart_panel(gfx, r1, &format!("TEMPERATURES ({})", state.settings.temperature_unit.suffix()), 30.0, 100.0, &["30°", "65°", "100°"]);
    let p1 = RectF::new(r1.left + 42.0, r1.top + 24.0, r1.right - 12.0, r1.bottom - 10.0);
    if state.metrics.cpu_temp {
        draw_series(gfx, p1, &series_from_history(&state.history, |s| s.cpu_temp_c), 30.0, 100.0, accent);
    }
    if state.metrics.gpu_temp {
        draw_series(gfx, p1, &series_from_history(&state.history, |s| s.gpu.as_ref().and_then(|g| g.temperature_c)), 30.0, 100.0, BLUE);
    }
    if state.metrics.sys_temp {
        draw_series(gfx, p1, &series_from_history(&state.history, |s| s.sys_temp_c), 30.0, 100.0, AMBER);
    }

    // Chart 2: Utilization
    let r2 = RectF::xywh(area.left, chart_top + chart_h + 10.0, area.width(), chart_h);
    draw_chart_panel(gfx, r2, "UTILIZATION (%)", 0.0, 100.0, &["0%", "50%", "100%"]);
    let p2 = RectF::new(r2.left + 42.0, r2.top + 24.0, r2.right - 12.0, r2.bottom - 10.0);
    if state.metrics.cpu_usage {
        draw_series(gfx, p2, &series_from_history(&state.history, |s| Some(s.cpu_usage_pct)), 0.0, 100.0, accent);
    }
    if state.metrics.gpu_usage {
        draw_series(gfx, p2, &series_from_history(&state.history, |s| s.gpu.as_ref().and_then(|g| g.usage_pct)), 0.0, 100.0, BLUE);
    }
    if state.metrics.ram_usage {
        draw_series(gfx, p2, &series_from_history(&state.history, |s| Some(s.ram_usage_pct)), 0.0, 100.0, GREEN);
    }

    // Chart 3: Fans / Clocks
    let r3 = RectF::xywh(area.left, chart_top + (chart_h + 10.0) * 2.0, area.width(), chart_h);
    let show_clocks = state.metrics.cpu_clock || state.metrics.gpu_clock;
    if show_clocks {
        draw_chart_panel(gfx, r3, "CLOCKS (MHz)", 0.0, 5200.0, &["0", "2.6G", "5.2G"]);
        let p3 = RectF::new(r3.left + 42.0, r3.top + 24.0, r3.right - 12.0, r3.bottom - 10.0);
        if state.metrics.cpu_clock {
            draw_series(gfx, p3, &series_from_history(&state.history, |s| s.cpu_freq_mhz), 0.0, 5200.0, accent);
        }
        if state.metrics.gpu_clock {
            draw_series(gfx, p3, &series_from_history(&state.history, |s| s.gpu.as_ref().and_then(|g| g.clock_mhz.map(|c| c as f32))), 0.0, 5200.0, BLUE);
        }
    } else {
        draw_chart_panel(gfx, r3, "FAN SPEED (RPM)", 0.0, 6500.0, &["0", "3.2k", "6.5k"]);
        let p3 = RectF::new(r3.left + 42.0, r3.top + 24.0, r3.right - 12.0, r3.bottom - 10.0);
        if state.metrics.cpu_rpm {
            draw_series(gfx, p3, &series_from_history(&state.history, |s| s.cpu_fan_rpm.map(|r| r as f32)), 0.0, 6500.0, accent);
        }
        if state.metrics.gpu_rpm {
            draw_series(gfx, p3, &series_from_history(&state.history, |s| s.gpu_fan_rpm.map(|r| r as f32)), 0.0, 6500.0, BLUE);
        }
    }
}

fn render_settings(gfx: &mut GfxContext, state: &mut AppState, area: RectF, accent: Rgb) {
    gfx.draw_text("Personal Settings", RectF::xywh(area.left, area.top, 260.0, 26.0), FontKind::Title, TEXT_PRIMARY, TextAlign::Left);

    let gap = 12.0;
    let half = (area.width() - gap) / 2.0;
    let y = area.top + 38.0;

    // Left column: App Preferences
    let left_box = RectF::xywh(area.left, y, half, 310.0);
    gfx.fill_round_rect(left_box, 3.0, BG_PANEL);
    gfx.draw_round_rect(left_box, 3.0, BORDER, 1.0);
    gfx.draw_text("APPLICATION", RectF::xywh(left_box.left + 14.0, y + 10.0, 140.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);

    let mut ry = y + 36.0;
    draw_toggle_row(gfx, state, left_box, ry, "Launch at startup", state.settings.launch_at_startup, accent, UiAction::ToggleLaunchAtStartup); ry += 32.0;
    draw_toggle_row(gfx, state, left_box, ry, "Minimize to tray on close", state.settings.minimize_to_tray, accent, UiAction::ToggleMinimizeToTray); ry += 32.0;
    draw_toggle_row(gfx, state, left_box, ry, "Start minimized", state.settings.start_minimized, accent, UiAction::ToggleStartMinimized); ry += 32.0;
    draw_toggle_row(gfx, state, left_box, ry, "Compact mode (420×540)", state.settings.compact_mode, accent, UiAction::ToggleCompact); ry += 36.0;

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

    // Right column: Verified Hardware / Device Settings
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

    // Dense key-value hardware table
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

    // Right column: Capability matrix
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

    // Checkup results strip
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
    gfx.draw_round_rect(rect, 3.0, BORDER, 1.0);
    gfx.draw_text(label, RectF::xywh(rect.left + 14.0, rect.top + 10.0, 80.0, 18.0), FontKind::Section, TEXT_SECONDARY, TextAlign::Left);

    let cx = rect.left + 88.0;
    let cy = rect.top + 106.0;
    gfx.draw_arc_gauge(cx, cy, 56.0, dial_frac, BG_CONTROL, accent, 8.0);
    gfx.draw_text(clock_val.unwrap_or("N/A"), RectF::xywh(cx - 48.0, cy - 16.0, 96.0, 26.0), FontKind::ValueMd, TEXT_PRIMARY, TextAlign::Center);
    gfx.draw_text(if clock_val.is_some() { unit } else { "" }, RectF::xywh(cx - 40.0, cy + 8.0, 80.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Center);

    let rx = rect.left + 174.0;
    let rw = (rect.right - rx - 14.0).max(80.0);
    gfx.draw_text("TEMPERATURE", RectF::xywh(rx, rect.top + 38.0, rw, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(temp_text, RectF::xywh(rx, rect.top + 52.0, rw, 28.0), FontKind::ValueLg, accent, TextAlign::Left);

    let use_txt = usage_pct.map(|u| format!("{u:.0}%")).unwrap_or_else(|| "N/A".into());
    gfx.draw_text("UTILIZATION", RectF::xywh(rx, rect.top + 92.0, rw, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(&use_txt, RectF::xywh(rx, rect.top + 106.0, rw, 22.0), FontKind::ValueMd, TEXT_PRIMARY, TextAlign::Left);

    gfx.draw_text("FAN SPEED", RectF::xywh(rx, rect.top + 138.0, rw, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(&fmt_rpm(rpm), RectF::xywh(rx, rect.top + 152.0, rw, 20.0), FontKind::BodySemi, TEXT_PRIMARY, TextAlign::Left);
}

fn draw_compact_cell(gfx: &mut GfxContext, x: f32, y: f32, w: f32, h: f32, title: &str, value: &str, sub: &str, color: Rgb) {
    let r = RectF::xywh(x, y, w, h);
    gfx.fill_round_rect(r, 3.0, BG_PANEL);
    gfx.draw_round_rect(r, 3.0, BORDER, 1.0);
    gfx.draw_text(title, RectF::xywh(x + 12.0, y + 7.0, w - 24.0, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    gfx.draw_text(value, RectF::xywh(x + 12.0, y + 21.0, w - 24.0, 26.0), FontKind::ValueMd, color, TextAlign::Left);
    gfx.draw_text(sub, RectF::xywh(x + 12.0, y + 46.0, w - 24.0, 16.0), FontKind::Tiny, TEXT_SECONDARY, TextAlign::Left);
}

fn draw_button(gfx: &mut GfxContext, state: &AppState, rect: RectF, label: &str, active: bool, accent: Rgb) {
    let hovered = is_hovered(state, rect);
    let fill = if active {
        accent
    } else if hovered {
        BG_CONTROL_HOVER
    } else {
        BG_CONTROL
    };
    let border = if active {
        accent
    } else if hovered {
        BORDER_STRONG
    } else {
        BORDER
    };
    gfx.fill_round_rect(rect, 3.0, fill);
    gfx.draw_round_rect(rect, 3.0, border, 1.0);
    gfx.draw_text(
        label,
        rect,
        if active { FontKind::BodySemi } else { FontKind::Small },
        TEXT_PRIMARY,
        TextAlign::Center,
    );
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
    let track = RectF::xywh(rect.left, cy - 2.0, rect.width(), 4.0);
    gfx.fill_rect(track, BG_CONTROL);
    let fill = RectF::xywh(rect.left, cy - 2.0, rect.width() * frac, 4.0);
    gfx.fill_rect(fill, accent);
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

fn draw_chart_panel(gfx: &mut GfxContext, rect: RectF, title: &str, min_y: f32, max_y: f32, labels: &[&str; 3]) {
    gfx.fill_round_rect(rect, 3.0, BG_PANEL);
    gfx.draw_round_rect(rect, 3.0, BORDER, 1.0);
    gfx.draw_text(title, RectF::xywh(rect.left + 12.0, rect.top + 5.0, 220.0, 16.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Left);
    let inner = RectF::new(rect.left + 42.0, rect.top + 24.0, rect.right - 12.0, rect.bottom - 10.0);
    draw_grid(gfx, inner, min_y, max_y, labels);
}

fn draw_grid(gfx: &mut GfxContext, inner: RectF, _min_y: f32, _max_y: f32, labels: &[&str; 3]) {
    gfx.draw_line(inner.left, inner.top, inner.right, inner.top, BORDER, 1.0);
    let mid_y = (inner.top + inner.bottom) * 0.5;
    gfx.draw_line(inner.left, mid_y, inner.right, mid_y, BORDER, 1.0);
    gfx.draw_line(inner.left, inner.bottom, inner.right, inner.bottom, BORDER, 1.0);
    gfx.draw_text(labels[2], RectF::xywh(inner.left - 40.0, inner.top - 7.0, 36.0, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Right);
    gfx.draw_text(labels[1], RectF::xywh(inner.left - 40.0, mid_y - 7.0, 36.0, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Right);
    gfx.draw_text(labels[0], RectF::xywh(inner.left - 40.0, inner.bottom - 7.0, 36.0, 14.0), FontKind::Tiny, TEXT_MUTED, TextAlign::Right);
}

fn draw_series(gfx: &mut GfxContext, inner: RectF, values: &[Option<f32>], min_y: f32, max_y: f32, color: Rgb) {
    if values.len() < 2 {
        return;
    }
    let span_y = (max_y - min_y).max(1.0);
    let step_x = inner.width() / (values.len() - 1).max(1) as f32;
    let mut pts = Vec::with_capacity(values.len());
    for (i, val) in values.iter().enumerate() {
        if let Some(v) = val {
            let x = inner.left + i as f32 * step_x;
            let frac = ((*v - min_y) / span_y).clamp(0.0, 1.0);
            let y = inner.bottom - frac * inner.height();
            pts.push((x, y));
        }
    }
    gfx.draw_polyline(&pts, color, 1.6);
}

fn series_from_history<F>(history: &[rustsense_core::TelemetrySnapshot], f: F) -> Vec<Option<f32>>
where
    F: Fn(&rustsense_core::TelemetrySnapshot) -> Option<f32>,
{
    history.iter().map(f).collect()
}

fn is_hovered(state: &AppState, rect: RectF) -> bool {
    state.hover_point.is_some_and(|(x, y)| rect.contains(x, y))
}

fn fmt_rpm(v: Option<u32>) -> String {
    v.map(|r| format!("{r} RPM")).unwrap_or_else(|| "N/A".into())
}

fn fmt_pct_clk(usage: Option<f32>, clk: Option<f32>) -> String {
    let u = usage.map(|x| format!("{x:.0}%")).unwrap_or_else(|| "N/A".into());
    let c = clk.map(|x| format!("{x:.0} MHz")).unwrap_or_else(|| "N/A".into());
    format!("{u} • {c}")
}

fn temp_rgb(temp: Option<f32>, default_accent: Rgb) -> Rgb {
    match temp {
        Some(t) if t >= 88.0 => RED,
        Some(t) if t >= 75.0 => AMBER,
        Some(_) => default_accent,
        None => TEXT_MUTED,
    }
}

