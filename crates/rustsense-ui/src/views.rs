//! Native Direct2D + DirectWrite views for RustSense 1.0.0.
//!
//! Uses the official RustSense logo bitmap assets and clean hardware-backed UI.

use rustsense_core::{
    AccentTheme, AudioMode, FanMode, FeatureStatus, PerformanceMode, SensorValidity, TelemetryPoint,
};
use rustsense_fan::default_curves;

use crate::gfx::{
    FontKind, GfxContext, Rgb, TextAlign, AMBER, BG_CANVAS, BG_CONTROL, BG_CONTROL_HOVER, BG_NAV,
    BG_PANEL, BG_PANEL_ALT, BG_SIDEBAR, BG_SIDEBAR_CARD, BORDER, BORDER_STRONG, CRIMSON, GREEN,
    ORANGE, ORANGE_DEEP, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::state::{
    AppState, CurveEditState, HitBox, RectF, ScenarioSubTab, SettingsCategory, Tab, TimeWindow,
    UiAction, RIGHT_SIDEBAR_WIDTH, STATUS_BAR_HEIGHT, TOP_BAR_HEIGHT,
};

fn accent(state: &AppState) -> Rgb {
    match state.settings.accent_theme {
        AccentTheme::Crimson => ORANGE,
        AccentTheme::Amber => AMBER,
        AccentTheme::Slate => Rgb::new(82, 148, 228),
    }
}

pub fn render(gfx: &mut GfxContext, state: &mut AppState, width: f32, height: f32) {
    state.hitboxes.clear();
    state.monitoring_chart_bounds = None;
    state.fan_curve_plot_bounds = None;

    gfx.fill_rect(RectF::xywh(0.0, 0.0, width, height), BG_CANVAS);

    if state.splash_active {
        render_splash(gfx, width, height);
        return;
    }

    if state.settings.compact_mode {
        render_compact(gfx, state, width, height);
        return;
    }

    let acc = accent(state);
    render_top_nav(gfx, state, width, acc);

    let sidebar_w = if state.sidebar_collapsed {
        0.0
    } else {
        RIGHT_SIDEBAR_WIDTH.min((width * 0.27).max(200.0))
    };
    let main_w = (width - sidebar_w).max(400.0);
    let body_top = TOP_BAR_HEIGHT;
    let body_h = (height - TOP_BAR_HEIGHT - STATUS_BAR_HEIGHT).max(200.0);
    let body = RectF::xywh(0.0, body_top, main_w, body_h);

    // Subtle warm ambient top edge glow bar (single flat hairline — no heavy gradients)
    gfx.fill_rect_a(RectF::xywh(0.0, body_top, main_w, 2.0), ORANGE_DEEP, 0.25);

    match state.active_tab {
        Tab::Home => render_home(gfx, state, body, acc),
        Tab::Scenario => render_scenario(gfx, state, body, acc),
        Tab::Settings => render_settings(gfx, state, body, acc),
        Tab::Checkup => render_checkup(gfx, state, body, acc),
        Tab::Monitoring => render_monitoring(gfx, state, body, acc),
    }

    if !state.sidebar_collapsed {
        let sb = RectF::xywh(main_w, body_top, sidebar_w, body_h + STATUS_BAR_HEIGHT);
        render_right_sidebar(gfx, state, sb, acc);
    }

    render_status_bar(
        gfx,
        state,
        RectF::xywh(0.0, height - STATUS_BAR_HEIGHT, main_w, STATUS_BAR_HEIGHT),
    );
}

// ============================================================================
// Global Shell — Top Horizontal Navigation, Persistent Right Sidebar, Status
// ============================================================================

fn render_top_nav(gfx: &mut GfxContext, state: &mut AppState, width: f32, acc: Rgb) {
    gfx.fill_rect(RectF::xywh(0.0, 0.0, width, TOP_BAR_HEIGHT), BG_NAV);
    gfx.draw_line(
        0.0,
        TOP_BAR_HEIGHT - 0.5,
        width,
        TOP_BAR_HEIGHT - 0.5,
        BORDER,
        1.0,
    );

    // Official RustSense logo + compact wordmark
    gfx.draw_official_logo_nav(22.0, TOP_BAR_HEIGHT * 0.5, 28.0);
    gfx.draw_text(
        "RUSTSENSE",
        RectF::xywh(40.0, 0.0, 92.0, TOP_BAR_HEIGHT),
        FontKind::Brand,
        TEXT_PRIMARY,
        TextAlign::Left,
    );

    // Horizontal navigation tabs (5 sections)
    let mut x = 148.0f32;
    let widths: [f32; 5] = [66.0, 84.0, 134.0, 78.0, 96.0];
    for (i, tab) in Tab::ALL.iter().enumerate() {
        let w = widths[i];
        let r = RectF::xywh(x, 0.0, w, TOP_BAR_HEIGHT);
        let active = state.active_tab == *tab;
        let hovered = is_hovered(state, r);
        if hovered && !active {
            gfx.fill_rect_a(r, BG_CONTROL_HOVER, 0.45);
        }
        gfx.draw_text(
            tab.label(),
            r,
            if active {
                FontKind::BodySemi
            } else {
                FontKind::Body
            },
            if active {
                TEXT_PRIMARY
            } else if hovered {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            TextAlign::Center,
        );
        if active {
            gfx.fill_rect(
                RectF::xywh(x + 4.0, TOP_BAR_HEIGHT - 3.0, w - 8.0, 3.0),
                acc,
            );
        }
        push_hit(state, r, UiAction::SelectTab(*tab));
        x += w + 10.0;
    }

    // Right-side utility buttons: Compact mode + Sidebar collapse toggle
    let sb_btn = RectF::xywh(width - 42.0, 9.0, 30.0, 24.0);
    draw_button(
        gfx,
        state,
        sb_btn,
        if state.sidebar_collapsed { "<<" } else { ">>" },
        !state.sidebar_collapsed,
        acc,
    );
    push_hit(state, sb_btn, UiAction::ToggleSidebar);

    let cmp_btn = RectF::xywh(width - 96.0, 9.0, 48.0, 24.0);
    draw_button(gfx, state, cmp_btn, "Mini", false, acc);
    push_hit(state, cmp_btn, UiAction::ToggleCompact);

    if state.is_mock {
        let mr = RectF::xywh(width - 154.0, 12.0, 50.0, 18.0);
        gfx.fill_rect_a(mr, AMBER, 0.2);
        gfx.draw_rect(mr, AMBER, 1.0);
        gfx.draw_text("MOCK", mr, FontKind::Tiny, AMBER, TextAlign::Center);
    }
}

fn render_right_sidebar(gfx: &mut GfxContext, state: &mut AppState, r: RectF, acc: Rgb) {
    gfx.fill_rect(r, BG_SIDEBAR);
    gfx.draw_line(r.left, r.top, r.left, r.bottom, BORDER_STRONG, 1.0);

    let pad = 12.0;
    let card_w = r.width() - pad * 2.0;
    let gap_y = 14.0;
    let mut y = r.top + 14.0;

    // 1. Scenario Profile Card
    let sc_h = 144.0;
    let sc = RectF::xywh(r.left + pad, y, card_w, sc_h);
    gfx.fill_rect(sc, BG_SIDEBAR_CARD);
    gfx.draw_rect(sc, BORDER, 1.0);
    gfx.draw_text(
        "Scenario Profile",
        RectF::xywh(sc.left + 10.0, sc.top + 6.0, card_w - 20.0, 20.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    gfx.draw_line(
        sc.left + 8.0,
        sc.top + 28.0,
        sc.right - 8.0,
        sc.top + 28.0,
        BORDER,
        1.0,
    );

    let active_prof = if state.active_profile.is_empty() {
        "Daily Use"
    } else {
        state.active_profile.as_str()
    };
    let sel_r = RectF::xywh(sc.left + 10.0, sc.top + 38.0, card_w - 20.0, 26.0);
    let sel_hov = is_hovered(state, sel_r);
    gfx.fill_rect(
        sel_r,
        if sel_hov {
            BG_CONTROL_HOVER
        } else {
            BG_PANEL_ALT
        },
    );
    gfx.draw_rect(sel_r, if sel_hov { acc } else { BORDER_STRONG }, 1.0);
    gfx.draw_text(
        active_prof,
        RectF::xywh(
            sel_r.left + 8.0,
            sel_r.top,
            sel_r.width() - 24.0,
            sel_r.height(),
        ),
        FontKind::Small,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        "v",
        RectF::xywh(sel_r.right - 18.0, sel_r.top, 14.0, sel_r.height()),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Center,
    );
    push_hit(state, sel_r, UiAction::CycleActiveProfile);

    let mode_lbl = state.active_power_plan_mode().label();
    let fan_lbl = state.fan_state.mode.label();
    draw_kv_mini(
        gfx,
        sc.left + 10.0,
        sc.top + 72.0,
        card_w - 20.0,
        "Mode",
        mode_lbl,
        TEXT_PRIMARY,
    );
    draw_kv_mini(
        gfx,
        sc.left + 10.0,
        sc.top + 94.0,
        card_w - 20.0,
        "Fan",
        fan_lbl,
        TEXT_PRIMARY,
    );

    let sc_det = RectF::xywh(sc.left + 1.0, sc.bottom - 24.0, card_w - 2.0, 23.0);
    gfx.fill_rect(sc_det, BG_PANEL_ALT);
    gfx.draw_line(
        sc.left,
        sc.bottom - 24.0,
        sc.right,
        sc.bottom - 24.0,
        BORDER,
        1.0,
    );
    gfx.draw_text(
        "Details >",
        RectF::xywh(
            sc_det.left,
            sc_det.top,
            sc_det.width() - 10.0,
            sc_det.height(),
        ),
        FontKind::Tiny,
        if is_hovered(state, sc_det) {
            acc
        } else {
            TEXT_PRIMARY
        },
        TextAlign::Right,
    );
    push_hit(state, sc_det, UiAction::SelectTab(Tab::Scenario));

    y += sc_h + gap_y;

    // 2. Monitoring 3x2 Mini Grid
    let mn_h = 186.0;
    let mn = RectF::xywh(r.left + pad, y, card_w, mn_h);
    gfx.fill_rect(mn, BG_SIDEBAR_CARD);
    gfx.draw_rect(mn, BORDER, 1.0);
    gfx.draw_text(
        "Monitoring",
        RectF::xywh(mn.left + 10.0, mn.top + 6.0, card_w - 20.0, 20.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    gfx.draw_line(
        mn.left + 8.0,
        mn.top + 28.0,
        mn.right - 8.0,
        mn.top + 28.0,
        BORDER,
        1.0,
    );

    let gpu_u = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .and_then(|g| g.usage_pct)
        .map(|v| format!("{v:.0}"))
        .unwrap_or_else(|| "--".into());
    let gpu_t = state.format_temp_num(
        state
            .latest
            .as_ref()
            .and_then(|s| s.gpu.as_ref())
            .and_then(|g| g.temperature_c),
    );
    let cpu_u = state
        .latest
        .as_ref()
        .map(|s| format!("{:.0}", s.cpu_usage_pct))
        .unwrap_or_else(|| "--".into());
    let cpu_t = state.format_temp_num(state.latest.as_ref().and_then(|s| s.cpu_temp_c));
    let sys_t = state.format_temp_num(state.latest.as_ref().and_then(|s| s.sys_temp_c));
    let ram_u = state
        .latest
        .as_ref()
        .map(|s| format!("{:.1}", s.ram_usage_pct))
        .unwrap_or_else(|| "--".into());
    let tsuf = state.settings.temperature_unit.suffix();

    let tiles = [
        ("GPU", gpu_u, "%"),
        ("GPU", gpu_t, tsuf),
        ("CPU", cpu_u, "%"),
        ("CPU", cpu_t, tsuf),
        ("System", sys_t, tsuf),
        ("RAM", ram_u, "%"),
    ];
    let gap = 6.0;
    let tw = (card_w - 20.0 - gap * 2.0) / 3.0;
    let th = 56.0;
    for (idx, (lbl, val, unit)) in tiles.iter().enumerate() {
        let col = (idx % 3) as f32;
        let row = (idx / 3) as f32;
        let tr = RectF::xywh(
            mn.left + 10.0 + col * (tw + gap),
            mn.top + 38.0 + row * (th + gap),
            tw,
            th,
        );
        gfx.fill_rect(tr, BG_PANEL_ALT);
        gfx.draw_rect(tr, BORDER, 0.8);
        gfx.draw_text(
            lbl,
            RectF::xywh(tr.left + 5.0, tr.top + 4.0, tw - 8.0, 14.0),
            FontKind::Tiny,
            TEXT_SECONDARY,
            TextAlign::Left,
        );
        gfx.draw_text(
            val,
            RectF::xywh(tr.left + 5.0, tr.top + 20.0, tw - 10.0, 24.0),
            FontKind::ValueMd,
            TEXT_PRIMARY,
            TextAlign::Left,
        );
        gfx.draw_text(
            unit,
            RectF::xywh(tr.left + 4.0, tr.bottom - 15.0, tw - 8.0, 12.0),
            FontKind::Tiny,
            TEXT_MUTED,
            TextAlign::Right,
        );
    }

    let mn_det = RectF::xywh(mn.left + 1.0, mn.bottom - 24.0, card_w - 2.0, 23.0);
    gfx.fill_rect(mn_det, BG_PANEL_ALT);
    gfx.draw_line(
        mn.left,
        mn.bottom - 24.0,
        mn.right,
        mn.bottom - 24.0,
        BORDER,
        1.0,
    );
    gfx.draw_text(
        "Details >",
        RectF::xywh(
            mn_det.left,
            mn_det.top,
            mn_det.width() - 10.0,
            mn_det.height(),
        ),
        FontKind::Tiny,
        if is_hovered(state, mn_det) {
            acc
        } else {
            TEXT_PRIMARY
        },
        TextAlign::Right,
    );
    push_hit(state, mn_det, UiAction::SelectTab(Tab::Monitoring));

    y += mn_h + gap_y;

    // 3. Live Update Card
    let lu_h = 128.0;
    let lu = RectF::xywh(r.left + pad, y, card_w, lu_h);
    gfx.fill_rect(lu, BG_SIDEBAR_CARD);
    gfx.draw_rect(lu, BORDER, 1.0);
    gfx.draw_text(
        "Live Update",
        RectF::xywh(lu.left + 10.0, lu.top + 6.0, card_w - 20.0, 20.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    gfx.draw_line(
        lu.left + 8.0,
        lu.top + 28.0,
        lu.right - 8.0,
        lu.top + 28.0,
        BORDER,
        1.0,
    );
    let up_status = state.update_status.clone();
    gfx.draw_text(
        &up_status,
        RectF::xywh(lu.left + 10.0, lu.top + 38.0, card_w - 20.0, 22.0),
        FontKind::Small,
        TEXT_SECONDARY,
        TextAlign::Center,
    );
    let chk = RectF::xywh(lu.left + 14.0, lu.top + 68.0, card_w - 28.0, 26.0);
    draw_button(gfx, state, chk, "Check Now", false, acc);
    push_hit(state, chk, UiAction::CheckUpdate);
    gfx.draw_text(
        &format!("RustSense v{}", env!("CARGO_PKG_VERSION")),
        RectF::xywh(lu.left + 10.0, lu.bottom - 24.0, card_w - 20.0, 18.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Center,
    );
}

fn render_status_bar(gfx: &mut GfxContext, state: &mut AppState, r: RectF) {
    gfx.fill_rect(r, BG_NAV);
    gfx.draw_line(r.left, r.top, r.right, r.top, BORDER, 1.0);

    let msg = state
        .error_message
        .as_deref()
        .unwrap_or(&state.status_message)
        .to_string();
    let msg_col = if state.error_message.is_some() {
        CRIMSON
    } else {
        TEXT_SECONDARY
    };
    gfx.draw_text(
        &msg,
        RectF::xywh(
            r.left + 14.0,
            r.top,
            (r.width() - 405.0).max(120.0),
            r.height(),
        ),
        FontKind::Tiny,
        msg_col,
        TextAlign::Left,
    );

    let live_lbl = if !state.service_connected {
        "Disconnected — click to retry"
    } else if state.is_mock {
        "Development simulation mode"
    } else {
        "Connected  •  Hardware monitoring active"
    };
    let st_r = RectF::xywh(r.right - 392.0, r.top, 380.0, r.height());
    gfx.draw_text(
        live_lbl,
        st_r,
        FontKind::Tiny,
        if !state.service_connected {
            CRIMSON
        } else if state.is_mock {
            AMBER
        } else {
            GREEN
        },
        TextAlign::Right,
    );
    if !state.service_connected {
        push_hit(state, st_r, UiAction::ReconnectService);
    }
}

// ============================================================================
// 1. HOME — Reference 1 (Left GPU|CPU Dial, Center Emblem+Mode, Right Temps)
// ============================================================================

fn render_home(gfx: &mut GfxContext, state: &mut AppState, body: RectF, acc: Rgb) {
    let pad = 22.0;
    let col_gap = 20.0;
    let left_w = ((body.width() - pad * 2.0 - col_gap * 2.0) * 0.34).clamp(210.0, 290.0);
    let right_w = left_w;
    let center_w = (body.width() - pad * 2.0 - col_gap * 2.0 - left_w - right_w).max(160.0);

    let lx = body.left + pad;
    let cx_left = lx + left_w + col_gap;
    let rx = cx_left + center_w + col_gap;

    // --- Left: GPU | CPU Frequency Dial Panel ---
    let dial_h = 266.0;
    let dial_r = RectF::xywh(lx, body.top + 38.0, left_w, dial_h);
    gfx.draw_nitro_panel(dial_r, BG_PANEL, BORDER, true);

    let dcx = dial_r.left + dial_r.width() * 0.5;
    let dcy = dial_r.top + dial_r.height() * 0.5;
    let rad = 92.0f32.min(dial_r.width() * 0.36);

    let (freq_mhz, max_mhz, usage_pct, freq_txt) = if state.home_dial_is_gpu {
        let g = state.latest.as_ref().and_then(|s| s.gpu.as_ref());
        let f = g.and_then(|g| g.clock_mhz).map(|c| c as f32);
        let mx = g.and_then(|g| g.max_clock_mhz).unwrap_or(2700) as f32;
        let u = g.and_then(|g| g.usage_pct);
        (
            f,
            mx,
            u,
            f.map(|v| format!("{v:.0}")).unwrap_or_else(|| "--".into()),
        )
    } else {
        let s = state.latest.as_ref();
        let f = s.and_then(|x| x.cpu_freq_mhz);
        let mx = s.and_then(|x| x.cpu_max_freq_mhz).unwrap_or(4600.0);
        let u = s.map(|x| x.cpu_usage_pct);
        (
            f,
            mx,
            u,
            f.map(|v| format!("{v:.0}")).unwrap_or_else(|| "--".into()),
        )
    };
    let frac = freq_mhz
        .map(|v| (v / max_mhz.max(1.0)).clamp(0.0, 1.0))
        .unwrap_or(0.0);
    gfx.draw_segmented_gauge(dcx, dcy, rad, frac, BG_PANEL_ALT, AMBER, acc, 11.0);

    // GPU | CPU toggle header inside the dial
    let tgl_r = RectF::xywh(dcx - 62.0, dcy - 44.0, 124.0, 22.0);
    gfx.draw_text(
        "GPU",
        RectF::xywh(tgl_r.left, tgl_r.top, 56.0, 22.0),
        if state.home_dial_is_gpu {
            FontKind::BodySemi
        } else {
            FontKind::Body
        },
        if state.home_dial_is_gpu {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        },
        TextAlign::Right,
    );
    gfx.draw_line(
        dcx,
        tgl_r.top + 4.0,
        dcx,
        tgl_r.bottom - 4.0,
        BORDER_STRONG,
        1.2,
    );
    gfx.draw_text(
        "CPU",
        RectF::xywh(dcx + 6.0, tgl_r.top, 56.0, 22.0),
        if !state.home_dial_is_gpu {
            FontKind::BodySemi
        } else {
            FontKind::Body
        },
        if !state.home_dial_is_gpu {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        },
        TextAlign::Left,
    );
    push_hit(state, tgl_r, UiAction::ToggleHomeDial);

    gfx.draw_text(
        "Frequency",
        RectF::xywh(dcx - 60.0, dcy - 22.0, 120.0, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Center,
    );
    gfx.draw_text(
        &freq_txt,
        RectF::xywh(dcx - 66.0, dcy - 8.0, 102.0, 34.0),
        FontKind::ValueXl,
        TEXT_PRIMARY,
        TextAlign::Center,
    );
    gfx.draw_text(
        "MHz",
        RectF::xywh(dcx + 28.0, dcy + 2.0, 34.0, 18.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );

    let bar_w = 88.0;
    let bar_r = RectF::xywh(dcx - bar_w * 0.5, dcy + 34.0, bar_w, 4.0);
    gfx.fill_rect(bar_r, BG_PANEL_ALT);
    let uf = (usage_pct.unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
    gfx.fill_rect(
        RectF::xywh(bar_r.left, bar_r.top, bar_r.width() * uf, 4.0),
        acc,
    );
    let u_txt = usage_pct
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|| "--".into());
    gfx.draw_text(
        &u_txt,
        RectF::xywh(dcx - 40.0, dcy + 42.0, 80.0, 16.0),
        FontKind::Small,
        TEXT_PRIMARY,
        TextAlign::Center,
    );
    push_hit(
        state,
        RectF::xywh(dcx - 60.0, dcy - 8.0, 120.0, 68.0),
        UiAction::SelectTab(Tab::Monitoring),
    );

    // Below dial: compact real hardware summary card (replaces Acer LiveArt promo card)
    let sum_top = dial_r.bottom + 18.0;
    let sum_h = (body.bottom - sum_top - 26.0).clamp(132.0, 196.0);
    let sum_r = RectF::xywh(lx, sum_top, left_w, sum_h);
    gfx.draw_nitro_panel(sum_r, BG_PANEL, BORDER, false);
    gfx.draw_text(
        "HARDWARE SUMMARY",
        RectF::xywh(sum_r.left + 12.0, sum_r.top + 8.0, left_w - 24.0, 16.0),
        FontKind::Tiny,
        acc,
        TextAlign::Left,
    );
    gfx.draw_line(
        sum_r.left + 12.0,
        sum_r.top + 26.0,
        sum_r.right - 12.0,
        sum_r.top + 26.0,
        BORDER,
        1.0,
    );

    let cpu_rpm = state
        .latest
        .as_ref()
        .and_then(|s| s.cpu_fan_rpm)
        .map(|r| format!("{r} RPM"))
        .unwrap_or_else(|| "--".into());
    let gpu_rpm = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu_fan_rpm)
        .map(|r| format!("{r} RPM"))
        .unwrap_or_else(|| "--".into());
    let ram_line = state
        .latest
        .as_ref()
        .map(|s| {
            format!(
                "{:.1} / {:.1} GB ({:.0}%)",
                s.ram_used_mb / 1024.0,
                s.ram_total_mb / 1024.0,
                s.ram_usage_pct
            )
        })
        .unwrap_or_else(|| "--".into());
    let batt_line = state
        .latest
        .as_ref()
        .map(|s| {
            let p = s
                .battery
                .percent
                .map(|v| format!("{v}%"))
                .unwrap_or_else(|| "--".into());
            let src = if s.battery.ac_online {
                if s.battery.charging {
                    "AC Charging"
                } else {
                    "AC Plugged"
                }
            } else {
                "Battery"
            };
            format!("{p}  •  {src}")
        })
        .unwrap_or_else(|| "--".into());
    let gpu_pwr = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .and_then(|g| g.power_watts)
        .map(|w| format!("{w:.1} W"))
        .unwrap_or_else(|| "--".into());

    let mut sy = sum_r.top + 34.0;
    let rw = left_w - 24.0;
    draw_kv_mini(
        gfx,
        sum_r.left + 12.0,
        sy,
        rw,
        "CPU Fan",
        &cpu_rpm,
        TEXT_PRIMARY,
    );
    sy += 22.0;
    draw_kv_mini(
        gfx,
        sum_r.left + 12.0,
        sy,
        rw,
        "GPU Fan",
        &gpu_rpm,
        TEXT_PRIMARY,
    );
    sy += 22.0;
    draw_kv_mini(
        gfx,
        sum_r.left + 12.0,
        sy,
        rw,
        "Memory",
        &ram_line,
        TEXT_PRIMARY,
    );
    sy += 22.0;
    draw_kv_mini(gfx, sum_r.left + 12.0, sy, rw, "GPU Power", &gpu_pwr, AMBER);
    sy += 22.0;
    draw_kv_mini(gfx, sum_r.left + 12.0, sy, rw, "Power", &batt_line, GREEN);
    push_hit(state, sum_r, UiAction::SelectTab(Tab::Checkup));

    // --- Center: Independent Brand Title + System Mode + RS Emblem ---
    let mid_x = cx_left + center_w * 0.5;
    gfx.draw_text(
        "RUSTSENSE",
        RectF::xywh(cx_left, body.top + 28.0, center_w, 24.0),
        FontKind::Title,
        acc,
        TextAlign::Center,
    );
    gfx.draw_text(
        "System Mode",
        RectF::xywh(cx_left, body.top + 54.0, center_w, 16.0),
        FontKind::Small,
        TEXT_SECONDARY,
        TextAlign::Center,
    );
    gfx.draw_line(
        mid_x - 68.0,
        body.top + 76.0,
        mid_x - 28.0,
        body.top + 76.0,
        BORDER_STRONG,
        1.0,
    );
    gfx.draw_line(
        mid_x + 28.0,
        body.top + 76.0,
        mid_x + 68.0,
        body.top + 76.0,
        BORDER_STRONG,
        1.0,
    );
    let mode_lbl = state.active_power_plan_mode().label();
    let mode_r = RectF::xywh(cx_left + 10.0, body.top + 76.0, center_w - 20.0, 26.0);
    gfx.draw_text(
        mode_lbl,
        mode_r,
        FontKind::Title,
        TEXT_PRIMARY,
        TextAlign::Center,
    );
    push_hit(state, mode_r, UiAction::SelectTab(Tab::Scenario));

    // Center official RustSense emblem + subtle hardware model tag
    let emblem_cy = body.top + body.height() * 0.52;
    let emblem_sz = (center_w * 0.88).clamp(132.0, 256.0);
    gfx.draw_official_logo_hero(mid_x, emblem_cy, emblem_sz);
    let model = if state.system_info.model.is_empty() {
        "Hardware information unavailable"
    } else {
        state.system_info.model.as_str()
    };
    gfx.draw_text(
        model,
        RectF::xywh(cx_left - 8.0, body.bottom - 52.0, center_w + 16.0, 18.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Center,
    );

    // Quick jump buttons beneath emblem
    let jb_w = 88.0;
    let sc_jb = RectF::xywh(mid_x - jb_w - 6.0, body.bottom - 30.0, jb_w, 22.0);
    let fn_jb = RectF::xywh(mid_x + 6.0, body.bottom - 30.0, jb_w, 22.0);
    draw_button(gfx, state, sc_jb, "Scenario", false, acc);
    draw_button(gfx, state, fn_jb, "Fan Control", false, acc);
    push_hit(state, sc_jb, UiAction::SelectTab(Tab::Scenario));
    push_hit(
        state,
        fn_jb,
        UiAction::SelectScenarioSubTab(ScenarioSubTab::FanControl),
    );

    // --- Right: Stacked TEMPERATURE Panel (GPU, CPU, System) ---
    let tp_r = RectF::xywh(rx, body.top + 38.0, right_w, body.height() - 64.0);
    gfx.draw_nitro_panel(tp_r, BG_PANEL, BORDER, true);
    gfx.draw_text(
        "TEMPERATURE",
        RectF::xywh(tp_r.left + 12.0, tp_r.top + 8.0, right_w - 24.0, 16.0),
        FontKind::Tiny,
        acc,
        TextAlign::Left,
    );

    let g_temp = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .and_then(|g| g.temperature_c);
    let c_temp = state.latest.as_ref().and_then(|s| s.cpu_temp_c);
    let s_temp = state.latest.as_ref().and_then(|s| s.sys_temp_c);
    let tsuf = state.settings.temperature_unit.suffix();

    let gauges = [("GPU", g_temp), ("CPU", c_temp), ("System", s_temp)];
    let slot_h = (tp_r.height() - 34.0) / 3.0;
    let g_rad = (slot_h * 0.34).clamp(38.0, 52.0);
    let gcx = tp_r.left + tp_r.width() * 0.5;
    for (i, (label, temp_opt)) in gauges.iter().enumerate() {
        let gcy = tp_r.top + 28.0 + slot_h * (i as f32 + 0.5);
        let frac = temp_opt.map(|t| (t / 100.0).clamp(0.0, 1.0)).unwrap_or(0.0);
        let hi = match *temp_opt {
            Some(t) if t >= 82.0 => CRIMSON,
            Some(t) if t >= 68.0 => ORANGE,
            Some(_) => AMBER,
            None => BORDER,
        };
        gfx.draw_segmented_gauge(gcx, gcy, g_rad, frac, BG_PANEL_ALT, AMBER, hi, 8.5);
        let val = state.format_temp_num(*temp_opt);
        let v_col = if temp_opt.is_some() {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        };
        gfx.draw_text(
            &val,
            RectF::xywh(gcx - 42.0, gcy - 16.0, 84.0, 26.0),
            FontKind::ValueLg,
            v_col,
            TextAlign::Center,
        );
        gfx.draw_text(
            tsuf,
            RectF::xywh(gcx - 24.0, gcy + 10.0, 48.0, 14.0),
            FontKind::Tiny,
            TEXT_SECONDARY,
            TextAlign::Center,
        );
        gfx.draw_text(
            label,
            RectF::xywh(gcx + g_rad - 10.0, gcy + g_rad - 14.0, 54.0, 16.0),
            FontKind::Small,
            TEXT_SECONDARY,
            TextAlign::Left,
        );
        let click_r = RectF::xywh(
            tp_r.left + 8.0,
            gcy - slot_h * 0.45,
            tp_r.width() - 16.0,
            slot_h * 0.9,
        );
        push_hit(state, click_r, UiAction::SelectTab(Tab::Monitoring));
    }
}

// ============================================================================
// 2. SCENARIO — Reference D (Profile Bar, Sub-Tabs, Mode / Fan / Advanced)
// ============================================================================

fn render_scenario(gfx: &mut GfxContext, state: &mut AppState, body: RectF, acc: Rgb) {
    let pad = 20.0;
    let x = body.left + pad;
    let w = body.width() - pad * 2.0;

    // Top Scenario Profile bar
    let bar_y = body.top + 14.0;
    gfx.draw_text(
        "Scenario Profile",
        RectF::xywh(x, bar_y, 110.0, 26.0),
        FontKind::BodySemi,
        TEXT_PRIMARY,
        TextAlign::Left,
    );

    let active_name = if state.active_profile.is_empty() {
        "Daily Use".to_string()
    } else {
        state.active_profile.clone()
    };
    let sel_r = RectF::xywh(x + 114.0, bar_y, 178.0, 26.0);
    let sel_hov = is_hovered(state, sel_r);
    gfx.fill_rect(
        sel_r,
        if sel_hov {
            BG_CONTROL_HOVER
        } else {
            BG_PANEL_ALT
        },
    );
    gfx.draw_rect(sel_r, if sel_hov { acc } else { BORDER_STRONG }, 1.0);
    gfx.draw_text(
        &active_name,
        RectF::xywh(sel_r.left + 10.0, sel_r.top, sel_r.width() - 28.0, 26.0),
        FontKind::Small,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        "v",
        RectF::xywh(sel_r.right - 20.0, sel_r.top, 16.0, 26.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Center,
    );
    push_hit(state, sel_r, UiAction::CycleActiveProfile);

    // Compact profile manager buttons
    let mut bx = sel_r.right + 10.0;
    let btn_new = RectF::xywh(bx, bar_y, 68.0, 26.0);
    draw_button(gfx, state, btn_new, "+ Custom", false, acc);
    push_hit(state, btn_new, UiAction::CreateCustomProfile);
    bx += 74.0;
    let btn_clone = RectF::xywh(bx, bar_y, 52.0, 26.0);
    draw_button(gfx, state, btn_clone, "Clone", false, acc);
    push_hit(
        state,
        btn_clone,
        UiAction::DuplicateProfile(active_name.clone()),
    );
    bx += 58.0;
    let btn_ren = RectF::xywh(bx, bar_y, 60.0, 26.0);
    draw_button(gfx, state, btn_ren, "Rename", false, acc);
    push_hit(state, btn_ren, UiAction::RenameProfile(active_name.clone()));
    bx += 66.0;
    let is_builtin = matches!(
        active_name.as_str(),
        "Daily Use" | "Gaming" | "Quiet Occasion"
    );
    if !is_builtin {
        let btn_del = RectF::xywh(bx, bar_y, 44.0, 26.0);
        draw_button(gfx, state, btn_del, "Del", false, CRIMSON);
        push_hit(state, btn_del, UiAction::DeleteProfile(active_name));
    }

    // Internal sub-tabs: Mode | Fan Control | Advanced Settings
    let sub_y = bar_y + 38.0;
    let mut sx = x;
    let sws = [62.0, 96.0, 128.0];
    for (i, st) in ScenarioSubTab::ALL.iter().enumerate() {
        let sw = sws[i];
        let sr = RectF::xywh(sx, sub_y, sw, 26.0);
        let active = state.scenario_subtab == *st;
        gfx.draw_text(
            st.label(),
            sr,
            if active {
                FontKind::BodySemi
            } else {
                FontKind::Body
            },
            if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
            TextAlign::Center,
        );
        if active {
            gfx.fill_rect(RectF::xywh(sx + 4.0, sr.bottom - 2.0, sw - 8.0, 2.0), acc);
        }
        push_hit(state, sr, UiAction::SelectScenarioSubTab(*st));
        sx += sw + 12.0;
    }
    gfx.draw_line(x, sub_y + 26.0, x + w, sub_y + 26.0, BORDER, 1.0);

    let panel_r = RectF::xywh(x, sub_y + 36.0, w, body.bottom - (sub_y + 36.0) - 14.0);
    gfx.draw_nitro_panel(panel_r, BG_PANEL, BORDER, true);

    match state.scenario_subtab {
        ScenarioSubTab::Mode => render_scenario_mode(gfx, state, panel_r, acc),
        ScenarioSubTab::FanControl => render_scenario_fan(gfx, state, panel_r, acc),
        ScenarioSubTab::Advanced => render_scenario_advanced(gfx, state, panel_r, acc),
    }
}

fn render_scenario_mode(gfx: &mut GfxContext, state: &mut AppState, pr: RectF, acc: Rgb) {
    let ac_online = state
        .latest
        .as_ref()
        .map(|s| s.battery.ac_online)
        .unwrap_or(true);
    let pwr_lbl = if ac_online {
        "AC Plugged In"
    } else {
        "On Battery"
    };
    gfx.draw_text(
        pwr_lbl,
        RectF::xywh(pr.left, pr.top + 14.0, pr.width(), 20.0),
        FontKind::Section,
        acc,
        TextAlign::Center,
    );

    let modes = [
        PerformanceMode::Quiet,
        PerformanceMode::Balanced,
        PerformanceMode::Performance,
        PerformanceMode::Turbo,
    ];
    let active_mode = state.active_power_plan_mode();
    let gap = 14.0;
    let tile_w = 132.0f32.min((pr.width() - 80.0 - gap * 3.0) / 4.0);
    let tile_h = 92.0;
    let total_w = tile_w * 4.0 + gap * 3.0;
    let tx0 = pr.left + (pr.width() - total_w) * 0.5;
    let ty = pr.top + 42.0;

    for (i, m) in modes.iter().enumerate() {
        let tr = RectF::xywh(tx0 + i as f32 * (tile_w + gap), ty, tile_w, tile_h);
        let sel = active_mode == *m;
        let hov = is_hovered(state, tr);
        gfx.fill_rect(
            tr,
            if sel {
                ORANGE_DEEP
            } else if hov {
                BG_CONTROL_HOVER
            } else {
                BG_PANEL_ALT
            },
        );
        gfx.draw_rect(
            tr,
            if sel { acc } else { BORDER },
            if sel { 1.6 } else { 1.0 },
        );
        if sel {
            gfx.fill_rect(RectF::xywh(tr.left, tr.top, tr.width(), 3.0), AMBER);
        }
        draw_mode_icon(
            gfx,
            tr.left + tile_w * 0.5,
            tr.top + 36.0,
            *m,
            if sel { TEXT_PRIMARY } else { TEXT_SECONDARY },
        );
        gfx.draw_text(
            m.label(),
            RectF::xywh(tr.left + 4.0, tr.bottom - 28.0, tile_w - 8.0, 22.0),
            if sel {
                FontKind::BodySemi
            } else {
                FontKind::Body
            },
            if sel { TEXT_PRIMARY } else { TEXT_SECONDARY },
            TextAlign::Center,
        );
        push_hit(state, tr, UiAction::SetPerformanceMode(*m));
    }

    let div_y = ty + tile_h + 22.0;
    gfx.draw_line(pr.left + 26.0, div_y, pr.right - 26.0, div_y, BORDER, 1.0);

    // Side-by-side GPU and CPU circular gauges (Reference D)
    let mid_x = pr.left + pr.width() * 0.5;
    let g_area_y = div_y + 20.0;
    let g_rad = 68.0f32.min((pr.bottom - g_area_y - 76.0) * 0.52).max(46.0);
    let gcy = g_area_y + g_rad + 14.0;

    let gpu = state.latest.as_ref().and_then(|s| s.gpu.as_ref());
    let g_clk = gpu.and_then(|g| g.clock_mhz).map(|c| c as f32);
    let g_max = gpu.and_then(|g| g.max_clock_mhz).unwrap_or(2700) as f32;
    let g_use = gpu.and_then(|g| g.usage_pct);
    let g_tmp = gpu.and_then(|g| g.temperature_c);
    let g_name = gpu.map(|g| g.name.as_str()).unwrap_or("Discrete GPU");
    draw_scenario_gauge(
        gfx,
        mid_x - 210.0,
        gcy,
        g_rad,
        "GPU",
        g_name,
        g_clk,
        g_max,
        g_use,
        state.format_temp(g_tmp),
        acc,
    );

    let cpu_clk = state.latest.as_ref().and_then(|s| s.cpu_freq_mhz);
    let cpu_max = state
        .latest
        .as_ref()
        .and_then(|s| s.cpu_max_freq_mhz)
        .unwrap_or(4600.0);
    let cpu_use = state.latest.as_ref().map(|s| s.cpu_usage_pct);
    let cpu_tmp = state.latest.as_ref().and_then(|s| s.cpu_temp_c);
    let c_name = if state.system_info.cpu_name.is_empty() {
        "Processor"
    } else {
        state.system_info.cpu_name.as_str()
    };
    draw_scenario_gauge(
        gfx,
        mid_x + 70.0,
        gcy,
        g_rad,
        "CPU",
        c_name,
        cpu_clk,
        cpu_max,
        cpu_use,
        state.format_temp(cpu_tmp),
        acc,
    );

    // Bottom introduction text (honest: OS-managed Windows power plan)
    let desc_y = pr.bottom - 48.0;
    gfx.draw_text(
        "Mode Description",
        RectF::xywh(pr.left, desc_y, pr.width(), 16.0),
        FontKind::Small,
        TEXT_PRIMARY,
        TextAlign::Center,
    );
    let d_text = format!(
        "{}  (Applied via Windows power scheme — OS Managed)",
        active_mode.description()
    );
    gfx.draw_text(
        &d_text,
        RectF::xywh(pr.left + 20.0, desc_y + 18.0, pr.width() - 40.0, 18.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Center,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_scenario_gauge(
    gfx: &mut GfxContext,
    cx: f32,
    cy: f32,
    rad: f32,
    title: &str,
    _subtitle: &str,
    clk_mhz: Option<f32>,
    max_mhz: f32,
    usage_pct: Option<f32>,
    temp_str: String,
    acc: Rgb,
) {
    let frac = clk_mhz
        .map(|c| (c / max_mhz.max(1.0)).clamp(0.0, 1.0))
        .unwrap_or(0.0);
    gfx.draw_segmented_gauge(cx, cy, rad, frac, BG_PANEL_ALT, AMBER, CRIMSON, 11.0);
    let rad_deg = (135.0 + frac * 270.0).to_radians();
    gfx.draw_line(
        cx,
        cy,
        cx + (rad - 16.0) * rad_deg.cos(),
        cy + (rad - 16.0) * rad_deg.sin(),
        acc,
        2.4,
    );
    gfx.fill_round_rect(RectF::xywh(cx - 4.0, cy - 4.0, 8.0, 8.0), 4.0, TEXT_PRIMARY);

    let tx = cx + rad + 26.0;
    gfx.draw_text(
        title,
        RectF::xywh(tx, cy - 58.0, 120.0, 20.0),
        FontKind::Title,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        "Core Clock",
        RectF::xywh(tx, cy - 36.0, 120.0, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    let clk_s = clk_mhz
        .map(|c| format!("{c:.0}"))
        .unwrap_or_else(|| "--".into());
    gfx.draw_text(
        &clk_s,
        RectF::xywh(tx, cy - 22.0, 96.0, 30.0),
        FontKind::ValueXl,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        "MHz",
        RectF::xywh(tx + 82.0, cy - 10.0, 34.0, 16.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Left,
    );
    let use_s = usage_pct
        .map(|u| format!("{u:.0}%"))
        .unwrap_or_else(|| "--".into());
    gfx.draw_text(
        "Usage",
        RectF::xywh(tx, cy + 12.0, 56.0, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        &use_s,
        RectF::xywh(tx, cy + 25.0, 62.0, 18.0),
        FontKind::BodySemi,
        AMBER,
        TextAlign::Left,
    );
    gfx.draw_text(
        "Temp",
        RectF::xywh(tx + 66.0, cy + 12.0, 56.0, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        &temp_str,
        RectF::xywh(tx + 66.0, cy + 25.0, 62.0, 18.0),
        FontKind::BodySemi,
        CRIMSON,
        TextAlign::Left,
    );
}

fn draw_mode_icon(gfx: &mut GfxContext, cx: f32, cy: f32, mode: PerformanceMode, col: Rgb) {
    match mode {
        PerformanceMode::Quiet => {
            gfx.draw_segmented_gauge(cx, cy, 13.0, 0.45, BG_PANEL, col, col, 2.0);
        }
        PerformanceMode::Balanced | PerformanceMode::Eco => {
            gfx.draw_line(cx - 12.0, cy - 9.0, cx + 12.0, cy - 9.0, col, 2.0);
            gfx.draw_line(cx - 12.0, cy - 9.0, cx, cy + 11.0, col, 2.0);
            gfx.draw_line(cx + 12.0, cy - 9.0, cx, cy + 11.0, col, 2.0);
        }
        PerformanceMode::Performance => {
            gfx.draw_segmented_gauge(cx, cy + 2.0, 14.0, 0.78, BORDER, col, col, 2.2);
            gfx.draw_line(cx, cy + 2.0, cx + 10.0, cy - 7.0, col, 2.2);
        }
        PerformanceMode::Turbo => {
            gfx.draw_round_rect(
                RectF::xywh(cx - 13.0, cy - 13.0, 26.0, 26.0),
                13.0,
                col,
                1.5,
            );
            gfx.fill_round_rect(RectF::xywh(cx - 3.0, cy - 3.0, 6.0, 6.0), 3.0, col);
            for k in 0..6 {
                let a0 = (k as f32 * 60.0).to_radians();
                let a1 = (k as f32 * 60.0 + 34.0).to_radians();
                gfx.draw_line(
                    cx + 3.0 * a0.cos(),
                    cy + 3.0 * a0.sin(),
                    cx + 11.5 * a1.cos(),
                    cy + 11.5 * a1.sin(),
                    col,
                    2.0,
                );
            }
        }
    }
}

fn render_scenario_fan(gfx: &mut GfxContext, state: &mut AppState, pr: RectF, acc: Rgb) {
    let x = pr.left + 16.0;
    let w = pr.width() - 32.0;
    let mut y = pr.top + 12.0;

    if state.fan_state.emergency_override_active {
        let warn = RectF::xywh(x, y, w, 24.0);
        gfx.fill_rect_a(warn, CRIMSON, 0.25);
        gfx.draw_rect(warn, CRIMSON, 1.0);
        gfx.draw_text(
            "THERMAL SAFETY OVERRIDE ACTIVE — FANS FORCED HIGH",
            warn,
            FontKind::Tiny,
            TEXT_PRIMARY,
            TextAlign::Center,
        );
        y += 30.0;
    }

    // Mode selector + live RPMs
    let auto_b = RectF::xywh(x, y, 66.0, 26.0);
    let max_b = RectF::xywh(x + 72.0, y, 66.0, 26.0);
    let cus_b = RectF::xywh(x + 144.0, y, 76.0, 26.0);
    let rst_b = RectF::xywh(x + 228.0, y, 96.0, 26.0);
    draw_button(
        gfx,
        state,
        auto_b,
        "Auto",
        state.fan_state.mode == FanMode::Auto,
        acc,
    );
    draw_button(
        gfx,
        state,
        max_b,
        "Max",
        state.fan_state.mode == FanMode::Max,
        CRIMSON,
    );
    draw_button(
        gfx,
        state,
        cus_b,
        "Custom",
        state.fan_state.mode == FanMode::Custom,
        AMBER,
    );
    draw_button(gfx, state, rst_b, "Restore Auto", false, GREEN);
    push_hit(state, auto_b, UiAction::SetFanMode(FanMode::Auto));
    push_hit(state, max_b, UiAction::SetFanMode(FanMode::Max));
    push_hit(state, cus_b, UiAction::SetFanMode(FanMode::Custom));
    push_hit(state, rst_b, UiAction::RestoreAutoFans);

    let cpu_rpm = state
        .latest
        .as_ref()
        .and_then(|s| s.cpu_fan_rpm)
        .map(|v| format!("{v} RPM"))
        .unwrap_or_else(|| "--".into());
    let gpu_rpm = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu_fan_rpm)
        .map(|v| format!("{v} RPM"))
        .unwrap_or_else(|| "--".into());
    gfx.draw_text(
        &format!("CPU: {cpu_rpm}    GPU: {gpu_rpm}"),
        RectF::xywh(x + 340.0, y, w - 340.0, 26.0),
        FontKind::BodySemi,
        TEXT_PRIMARY,
        TextAlign::Right,
    );
    y += 34.0;

    // CPU & GPU fixed-speed sliders (side by side)
    let half_w = (w - 16.0) * 0.5;
    draw_fan_slider_row(
        gfx,
        state,
        RectF::xywh(x, y, half_w, 46.0),
        "CPU Fan",
        state.cpu_slider_pct,
        UiAction::DragCpuSlider,
        UiAction::ApplyCpuFan,
        acc,
    );
    draw_fan_slider_row(
        gfx,
        state,
        RectF::xywh(x + half_w + 16.0, y, half_w, 46.0),
        "GPU Fan",
        state.gpu_slider_pct,
        UiAction::DragGpuSlider,
        UiAction::ApplyGpuFan,
        acc,
    );
    y += 54.0;

    // Curve preset bar + edit state pill
    let presets = default_curves();
    let mut px = x;
    for (i, c) in presets.iter().enumerate() {
        let pb = RectF::xywh(px, y, 82.0, 24.0);
        draw_button(gfx, state, pb, &c.name, state.curve_preset_idx == i, acc);
        push_hit(state, pb, UiAction::SelectCurvePreset(i));
        px += 88.0;
    }
    let st_col = match state.curve_edit_state {
        CurveEditState::Saved => TEXT_SECONDARY,
        CurveEditState::Pending => AMBER,
        CurveEditState::Active => GREEN,
    };
    let badge = RectF::xywh(px + 6.0, y + 3.0, 62.0, 18.0);
    gfx.fill_rect_a(badge, st_col, 0.18);
    gfx.draw_rect(badge, st_col, 1.0);
    gfx.draw_text(
        state.curve_edit_state.label(),
        badge,
        FontKind::Tiny,
        st_col,
        TextAlign::Center,
    );

    let clr_b = RectF::xywh(x + w - 58.0, y, 58.0, 24.0);
    let app_b = RectF::xywh(clr_b.left - 96.0, y, 90.0, 24.0);
    let rstc_b = RectF::xywh(app_b.left - 58.0, y, 52.0, 24.0);
    let rem_b = RectF::xywh(rstc_b.left - 48.0, y, 42.0, 24.0);
    let add_b = RectF::xywh(rem_b.left - 48.0, y, 42.0, 24.0);
    draw_button(gfx, state, add_b, "+ Pt", false, acc);
    draw_button(gfx, state, rem_b, "- Pt", false, acc);
    draw_button(gfx, state, rstc_b, "Reset", false, acc);
    draw_button(
        gfx,
        state,
        app_b,
        "Apply Curve",
        state.curve_edit_state == CurveEditState::Pending,
        GREEN,
    );
    draw_button(gfx, state, clr_b, "Clear", false, CRIMSON);
    push_hit(state, add_b, UiAction::AddCurvePoint);
    push_hit(state, rem_b, UiAction::RemoveCurvePoint);
    push_hit(state, rstc_b, UiAction::ResetCurve);
    push_hit(state, app_b, UiAction::ApplyActiveCurve);
    push_hit(state, clr_b, UiAction::ClearFanCurve);
    y += 32.0;

    // Interactive curve plot
    let plot_h = (pr.bottom - y - 34.0).max(120.0);
    let plot = RectF::xywh(x + 36.0, y + 6.0, w - 50.0, plot_h);
    gfx.fill_rect(plot, BG_CANVAS);
    gfx.draw_rect(plot, BORDER, 1.0);
    state.fan_curve_plot_bounds = Some(plot);

    for pct in [30, 50, 70, 90, 100] {
        let fy = (pct as f32 - 30.0) / 70.0;
        let ly = plot.bottom - fy * plot.height();
        gfx.draw_line(plot.left, ly, plot.right, ly, BG_PANEL_ALT, 1.0);
        gfx.draw_text(
            &format!("{pct}%"),
            RectF::xywh(x - 2.0, ly - 8.0, 34.0, 16.0),
            FontKind::Tiny,
            TEXT_MUTED,
            TextAlign::Right,
        );
    }
    for temp in [30, 45, 60, 75, 90, 100] {
        let fx = (temp as f32 - 30.0) / 70.0;
        let lx = plot.left + fx * plot.width();
        gfx.draw_line(lx, plot.top, lx, plot.bottom, BG_PANEL_ALT, 1.0);
        gfx.draw_text(
            &format!("{temp}°"),
            RectF::xywh(lx - 14.0, plot.bottom + 2.0, 28.0, 14.0),
            FontKind::Tiny,
            TEXT_MUTED,
            TextAlign::Center,
        );
    }

    // Live temperature vertical indicator
    if let Some(t) = state.latest.as_ref().and_then(|s| s.cpu_temp_c) {
        let fx = ((t - 30.0) / 70.0).clamp(0.0, 1.0);
        let lx = plot.left + fx * plot.width();
        gfx.draw_line(lx, plot.top, lx, plot.bottom, AMBER, 1.2);
    }

    let pts: Vec<(f32, f32)> = state
        .active_curve
        .points
        .iter()
        .map(|p| {
            let fx = ((p.temp_c - 30.0) / 70.0).clamp(0.0, 1.0);
            let fy = ((p.speed_pct as f32 - 30.0) / 70.0).clamp(0.0, 1.0);
            (
                plot.left + fx * plot.width(),
                plot.bottom - fy * plot.height(),
            )
        })
        .collect();
    gfx.draw_polyline(&pts, acc, 2.2);

    for (i, &(px_i, py_i)) in pts.iter().enumerate() {
        let handle = RectF::xywh(px_i - 8.0, py_i - 8.0, 16.0, 16.0);
        gfx.fill_round_rect(RectF::xywh(px_i - 5.0, py_i - 5.0, 10.0, 10.0), 5.0, acc);
        gfx.draw_round_rect(
            RectF::xywh(px_i - 5.0, py_i - 5.0, 10.0, 10.0),
            5.0,
            TEXT_PRIMARY,
            1.0,
        );
        let lbl = format!(
            "{:.0}°/{}%",
            state.active_curve.points[i].temp_c, state.active_curve.points[i].speed_pct
        );
        gfx.draw_text(
            &lbl,
            RectF::xywh(px_i - 26.0, py_i - 21.0, 52.0, 13.0),
            FontKind::Tiny,
            TEXT_SECONDARY,
            TextAlign::Center,
        );
        push_hit(state, handle, UiAction::DragCurvePoint(i));
    }

    gfx.draw_text(
        "Drag control points to edit • Safety floor 30% • Auto-override at critical thermal threshold",
        RectF::xywh(x, pr.bottom - 20.0, w, 16.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Center,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_fan_slider_row(
    gfx: &mut GfxContext,
    state: &mut AppState,
    r: RectF,
    label: &str,
    pct: u8,
    drag_action: UiAction,
    apply_action: UiAction,
    acc: Rgb,
) {
    gfx.fill_rect(r, BG_PANEL_ALT);
    gfx.draw_rect(r, BORDER, 1.0);
    gfx.draw_text(
        label,
        RectF::xywh(r.left + 10.0, r.top + 4.0, 66.0, 16.0),
        FontKind::Small,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        &format!("{pct}%"),
        RectF::xywh(r.right - 108.0, r.top + 4.0, 40.0, 16.0),
        FontKind::BodySemi,
        acc,
        TextAlign::Right,
    );

    let track = RectF::xywh(r.left + 10.0, r.top + 27.0, r.width() - 82.0, 8.0);
    gfx.fill_rect(track, BG_CANVAS);
    gfx.draw_rect(track, BORDER, 0.8);
    let frac = ((pct as f32 - 30.0) / 70.0).clamp(0.0, 1.0);
    gfx.fill_rect(
        RectF::xywh(track.left, track.top, track.width() * frac, 8.0),
        acc,
    );
    let kx = track.left + track.width() * frac;
    gfx.fill_rect(
        RectF::xywh(kx - 4.0, track.top - 3.0, 8.0, 14.0),
        TEXT_PRIMARY,
    );
    push_hit(
        state,
        RectF::xywh(track.left - 4.0, track.top - 8.0, track.width() + 8.0, 24.0),
        drag_action,
    );

    let app_b = RectF::xywh(r.right - 64.0, r.top + 11.0, 54.0, 24.0);
    draw_button(gfx, state, app_b, "Apply", false, acc);
    push_hit(state, app_b, apply_action);
}

fn render_scenario_advanced(gfx: &mut GfxContext, state: &mut AppState, pr: RectF, acc: Rgb) {
    let x = pr.left + 20.0;
    let w = pr.width() - 40.0;
    let mut y = pr.top + 16.0;

    // DTS Audio Mode (8 verified modes)
    gfx.draw_text(
        "DTS Audio Mode",
        RectF::xywh(x, y, 220.0, 18.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    gfx.draw_text(
        "Hardware/APO4 preset",
        RectF::xywh(x + 220.0, y, w - 220.0, 18.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Right,
    );
    y += 24.0;
    let gap = 8.0;
    let aw = (w - gap * 3.0) / 4.0;
    for (i, m) in AudioMode::ALL.iter().enumerate() {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let br = RectF::xywh(x + col * (aw + gap), y + row * 32.0, aw, 26.0);
        let active = state.toggles.sound_mode == Some(*m);
        draw_button(gfx, state, br, m.label(), active, acc);
        push_hit(state, br, UiAction::SetSoundMode(*m));
    }
    y += 76.0;
    gfx.draw_line(x, y, x + w, y, BORDER, 1.0);
    y += 14.0;

    // Windows Power Schemes (OS Managed)
    gfx.draw_text(
        "Windows Power Schemes (OS Managed)",
        RectF::xywh(x, y, 300.0, 18.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    y += 24.0;
    let plans: Vec<_> = state.power_plans.iter().take(4).cloned().collect();
    if plans.is_empty() {
        gfx.draw_text(
            "No power schemes reported yet.",
            RectF::xywh(x, y, w, 20.0),
            FontKind::Small,
            TEXT_MUTED,
            TextAlign::Left,
        );
        y += 26.0;
    } else {
        for p in plans {
            let pr_r = RectF::xywh(x, y, w, 26.0);
            gfx.fill_rect(
                pr_r,
                if p.active {
                    BG_CONTROL_HOVER
                } else {
                    BG_PANEL_ALT
                },
            );
            gfx.draw_rect(pr_r, if p.active { acc } else { BORDER }, 1.0);
            gfx.draw_text(
                &p.name,
                RectF::xywh(pr_r.left + 10.0, pr_r.top, pr_r.width() - 90.0, 26.0),
                FontKind::Small,
                TEXT_PRIMARY,
                TextAlign::Left,
            );
            gfx.draw_text(
                if p.active { "Active" } else { "Activate" },
                RectF::xywh(pr_r.right - 78.0, pr_r.top, 68.0, 26.0),
                FontKind::Tiny,
                if p.active { GREEN } else { TEXT_SECONDARY },
                TextAlign::Right,
            );
            push_hit(state, pr_r, UiAction::SetPowerPlan(p.guid));
            y += 30.0;
        }
    }
    y += 10.0;
    gfx.draw_line(x, y, x + w, y, BORDER, 1.0);
    y += 14.0;

    // Explicit Unsupported Hardware Matrix (honest — never fakes controls)
    gfx.draw_text(
        "Hardware Feature Gate",
        RectF::xywh(x, y, w, 18.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    y += 24.0;
    draw_status_row(
        gfx,
        x,
        y,
        w,
        "GPU Overclocking",
        state.capabilities.gpu_overclocking,
        "RTX 5050 DEV_2D98 absent from vendor OC table",
    );
    y += 28.0;
    draw_status_row(
        gfx,
        x,
        y,
        w,
        "LCD Overdrive",
        state.capabilities.lcd_overdrive,
        "Disabled (0) in Nitro ANV15-52 firmware",
    );
    y += 28.0;
    draw_status_row(
        gfx,
        x,
        y,
        w,
        "GPU Mode Switch",
        state.capabilities.gpu_mode_switch,
        "Optimus hybrid switching managed by NVIDIA driver",
    );
    y += 28.0;
    draw_status_row(
        gfx,
        x,
        y,
        w,
        "Fan Control (WMI)",
        state.capabilities.fan_control,
        "Verified capability; safety override always active",
    );
}

// ============================================================================
// 3. PERSONAL SETTINGS — Reference C (Left Category Rail + Grouped Panels)
// ============================================================================

fn render_settings(gfx: &mut GfxContext, state: &mut AppState, body: RectF, acc: Rgb) {
    let pad = 20.0;
    gfx.draw_text(
        "Personal Settings",
        RectF::xywh(body.left + pad, body.top + 14.0, 260.0, 22.0),
        FontKind::Title,
        TEXT_PRIMARY,
        TextAlign::Left,
    );

    let rail_w = 192.0;
    let top_y = body.top + 46.0;
    let rail_r = RectF::xywh(body.left + pad, top_y, rail_w, 178.0);
    gfx.draw_nitro_panel(rail_r, BG_PANEL, BORDER, false);

    for (i, cat) in SettingsCategory::ALL.iter().enumerate() {
        let cr = RectF::xywh(
            rail_r.left + 2.0,
            rail_r.top + 12.0 + i as f32 * 38.0,
            rail_w - 4.0,
            34.0,
        );
        let active = state.settings_cat == *cat;
        if active {
            gfx.fill_rect_a(cr, ORANGE_DEEP, 0.35);
            gfx.fill_rect(
                RectF::xywh(cr.left, cr.top + 6.0, 3.0, cr.height() - 12.0),
                acc,
            );
        } else if is_hovered(state, cr) {
            gfx.fill_rect_a(cr, BG_CONTROL_HOVER, 0.45);
        }
        gfx.draw_text(
            cat.label(),
            RectF::xywh(cr.left + 16.0, cr.top, cr.width() - 20.0, cr.height()),
            if active {
                FontKind::BodySemi
            } else {
                FontKind::Body
            },
            if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
            TextAlign::Left,
        );
        push_hit(state, cr, UiAction::SelectSettingsCategory(*cat));
    }

    let content_x = rail_r.right + 18.0;
    let content_w = (body.right - pad - content_x).max(320.0);
    let cp = RectF::xywh(content_x, top_y, content_w, body.bottom - top_y - 18.0);
    gfx.draw_nitro_panel(cp, BG_PANEL, BORDER, true);

    let x = cp.left + 20.0;
    let w = cp.width() - 40.0;
    let mut y = cp.top + 14.0;

    match state.settings_cat {
        SettingsCategory::Battery => {
            gfx.draw_text(
                "Battery & Charge",
                RectF::xywh(x, y, w, 20.0),
                FontKind::Section,
                acc,
                TextAlign::Left,
            );
            y += 28.0;
            gfx.draw_line(x, y, x + w, y, BORDER, 1.0);
            y += 14.0;

            let batt_pct = state
                .latest
                .as_ref()
                .and_then(|s| s.battery.percent)
                .map(|v| format!("{v}%"))
                .unwrap_or_else(|| "--".into());
            let ac = state
                .latest
                .as_ref()
                .map(|s| {
                    if s.battery.ac_online {
                        if s.battery.charging {
                            "AC Plugged In — Charging"
                        } else {
                            "AC Plugged In — Holding"
                        }
                    } else {
                        "Discharging on Battery"
                    }
                })
                .unwrap_or("Unknown");
            draw_kv_mini(gfx, x, y, w, "Current Charge", &batt_pct, TEXT_PRIMARY);
            y += 22.0;
            draw_kv_mini(gfx, x, y, w, "Power State", ac, GREEN);
            y += 30.0;

            // Honest status for firmware/CareCenter proprietary toggles
            draw_info_note(
                gfx,
                RectF::xywh(x, y, w, 66.0),
                "Optimized Battery Charging (80% Limit) — Firmware Managed",
                "This laptop's 80% cap is controlled by Acer CareCenter's encrypted service channel. RustSense reads live status cleanly and does not send unverified EC writes.",
                AMBER,
            );
            y += 78.0;
            draw_info_note(
                gfx,
                RectF::xywh(x, y, w, 58.0),
                "Power-off USB Charger — Not Exposed",
                "No unprivileged Windows API is available for offline USB power delivery on ANV15-52; configure this in BIOS or OEM utility if needed.",
                TEXT_SECONDARY,
            );
            y += 72.0;
            let jmp = RectF::xywh(x, y, 220.0, 26.0);
            draw_button(
                gfx,
                state,
                jmp,
                "See Battery Health in Checkup >",
                false,
                acc,
            );
            push_hit(state, jmp, UiAction::SelectTab(Tab::Checkup));
        }
        SettingsCategory::Screen => {
            gfx.draw_text(
                "Screen",
                RectF::xywh(x, y, w, 20.0),
                FontKind::Section,
                acc,
                TextAlign::Left,
            );
            y += 28.0;
            gfx.draw_line(x, y, x + w, y, BORDER, 1.0);
            y += 14.0;

            let dps = state.toggles.display_power_saver.unwrap_or(false);
            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Display Power Saver",
                "Automatically lower panel refresh rate when AC power is disconnected.",
                dps,
                UiAction::ToggleDisplayPowerSaver,
                acc,
            );
            y += 66.0;

            let res = if state.system_info.display_resolution.is_empty() {
                "Detecting...".to_string()
            } else {
                state.system_info.display_resolution.clone()
            };
            let hz = state
                .latest
                .as_ref()
                .and_then(|s| s.active_refresh_hz)
                .or(state.system_info.display_refresh_hz)
                .map(|h| format!("{h} Hz"))
                .unwrap_or_else(|| "--".into());
            draw_kv_mini(gfx, x, y, w, "Native Resolution", &res, TEXT_PRIMARY);
            y += 24.0;
            draw_kv_mini(gfx, x, y, w, "Current Refresh Rate", &hz, acc);
            y += 34.0;

            draw_info_note(
                gfx,
                RectF::xywh(x, y, w, 58.0),
                "Blue Light Shield — Use Windows Night Light",
                "No public OEM API exists for Acer's Bluelight Shield filter; use Windows Display Night Light for color temperature control.",
                TEXT_SECONDARY,
            );
        }
        SettingsCategory::Keyboard => {
            gfx.draw_text(
                "Keyboard",
                RectF::xywh(x, y, w, 20.0),
                FontKind::Section,
                acc,
                TextAlign::Left,
            );
            y += 28.0;
            gfx.draw_line(x, y, x + w, y, BORDER, 1.0);
            y += 14.0;

            let sticky = state.toggles.sticky_key.unwrap_or(false);
            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Sticky Keys",
                "Press one modifier key at a time for Windows keyboard shortcuts.",
                sticky,
                UiAction::ToggleStickyKey,
                acc,
            );
            y += 64.0;

            let win_locked = !state.toggles.win_key_enabled.unwrap_or(true);
            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Lock Windows Key",
                "Prevent accidental Start Menu presses during gaming sessions.",
                win_locked,
                UiAction::ToggleWinKey,
                acc,
            );
            y += 64.0;

            let bl30 = state.toggles.backlight_30s.unwrap_or(false);
            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Backlight off after 30 seconds",
                "Turn off keyboard backlight automatically when idle for 30 s.",
                bl30,
                UiAction::ToggleBacklight30s,
                acc,
            );
        }
        SettingsCategory::System => {
            // Section 1: System Information (compact 2x2 grid)
            gfx.draw_text(
                "System Information",
                RectF::xywh(x, y, w, 18.0),
                FontKind::Section,
                acc,
                TextAlign::Left,
            );
            y += 22.0;
            gfx.draw_line(x, y, x + w, y, BORDER, 1.0);
            y += 8.0;

            let col_w = (w - 28.0) * 0.5;
            let win_s = if state.system_info.os_build.is_empty() {
                "Windows 10/11".to_string()
            } else {
                format!("Windows (Build {})", state.system_info.os_build)
            };
            let app_s = format!("RustSense {}", env!("CARGO_PKG_VERSION"));
            let reg_s = if state.startup_registered {
                "Registered (HKCU Run)"
            } else {
                "Not registered"
            };
            let svc_s = if state.service_connected {
                "Connected"
            } else {
                "Disconnected"
            };

            draw_kv_mini(gfx, x, y, col_w, "Windows", &win_s, TEXT_PRIMARY);
            draw_kv_mini(gfx, x + col_w + 28.0, y, col_w, "Application", &app_s, acc);
            y += 20.0;
            draw_kv_mini(
                gfx,
                x,
                y,
                col_w,
                "Startup",
                reg_s,
                if state.startup_registered {
                    GREEN
                } else {
                    TEXT_SECONDARY
                },
            );
            draw_kv_mini(
                gfx,
                x + col_w + 28.0,
                y,
                col_w,
                "Service",
                svc_s,
                if state.service_connected {
                    GREEN
                } else {
                    CRIMSON
                },
            );
            y += 28.0;

            // Section 2: System Boot Effect (honest separation of firmware vs Windows vs splash)
            gfx.draw_text(
                "System Boot Effect",
                RectF::xywh(x, y, w, 18.0),
                FontKind::Section,
                acc,
                TextAlign::Left,
            );
            let fw_badge = RectF::xywh(x + w - 196.0, y, 196.0, 18.0);
            gfx.fill_rect_a(fw_badge, AMBER, 0.14);
            gfx.draw_rect(fw_badge, AMBER, 0.8);
            gfx.draw_text(
                "Firmware Managed — Not Exposed",
                fw_badge,
                FontKind::Tiny,
                AMBER,
                TextAlign::Center,
            );
            y += 22.0;
            gfx.draw_line(x, y, x + w, y, BORDER, 1.0);
            y += 8.0;

            draw_info_note(
                gfx,
                RectF::xywh(x, y, w, 62.0),
                "BIOS / UEFI Boot Logo — Firmware Managed",
                "Windows provides no safe universal API to replace the manufacturer BIOS boot logo. RustSense does not perform undocumented firmware writes; startup & splash below are Windows/app-level.",
                AMBER,
            );
            y += 70.0;

            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Start RustSense when Windows starts",
                "Per-user Run key (HKCU\\...\\Run); no admin rights required.",
                state.startup_registered,
                UiAction::ToggleLaunchAtStartup,
                acc,
            );
            y += 40.0;
            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Start minimized",
                "Launch directly into the system tray (--minimized).",
                state.settings.start_minimized,
                UiAction::ToggleStartMinimized,
                acc,
            );
            y += 40.0;
            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Auto-start monitoring service",
                "Launch rustsense-service.exe automatically when the UI starts.",
                state.settings.auto_start_service,
                UiAction::ToggleAutoStartService,
                acc,
            );
            y += 40.0;
            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Restore previous view on launch",
                "Reopen the last active tab (including Monitoring) on startup.",
                state.settings.restore_monitoring_state,
                UiAction::ToggleRestoreView,
                acc,
            );
            y += 40.0;

            // RustSense startup splash toggle + duration pill
            let sp_lbl = format!("{} ms", state.settings.startup_splash_ms);
            gfx.draw_text(
                "RustSense startup splash",
                RectF::xywh(x, y, w - 140.0, 18.0),
                FontKind::BodySemi,
                TEXT_PRIMARY,
                TextAlign::Left,
            );
            gfx.draw_text(
                "Shows the official RustSense logo while launching (app-level).",
                RectF::xywh(x, y + 18.0, w - 140.0, 16.0),
                FontKind::Tiny,
                TEXT_SECONDARY,
                TextAlign::Left,
            );
            let dur_r = RectF::xywh(x + w - 122.0, y + 6.0, 68.0, 22.0);
            draw_button(gfx, state, dur_r, &sp_lbl, false, acc);
            push_hit(state, dur_r, UiAction::CycleSplashDuration);
            let sw = RectF::xywh(x + w - 44.0, y + 6.0, 42.0, 22.0);
            let sp_on = state.settings.startup_splash_enabled;
            gfx.fill_round_rect(sw, 11.0, if sp_on { acc } else { BG_CONTROL });
            gfx.draw_round_rect(sw, 11.0, if sp_on { acc } else { BORDER_STRONG }, 1.0);
            let kx = if sp_on {
                sw.right - 19.0
            } else {
                sw.left + 3.0
            };
            gfx.fill_round_rect(RectF::xywh(kx, sw.top + 3.0, 16.0, 16.0), 8.0, TEXT_PRIMARY);
            push_hit(state, sw, UiAction::ToggleStartupSplash);
            y += 42.0;

            // Section 3: Compact Application Preferences
            gfx.draw_line(x, y, x + w, y, BORDER, 1.0);
            y += 8.0;
            draw_toggle_row(
                gfx,
                state,
                x,
                y,
                w,
                "Minimize to system tray",
                "Keep RustSense monitoring in the tray when closing the window.",
                state.settings.minimize_to_tray,
                UiAction::ToggleMinimizeToTray,
                acc,
            );
            y += 42.0;

            // Inline selector strip: Temp unit | Telemetry Interval | Log Level
            let sw3 = (w - 24.0) / 3.0;
            draw_setting_selector(
                gfx,
                state,
                x,
                y,
                sw3,
                "Temp Unit",
                state.settings.temperature_unit.suffix(),
                UiAction::ToggleTempUnit,
                acc,
            );
            let interval_s = format!("{} ms", state.settings.sampling_interval_ms);
            draw_setting_selector(
                gfx,
                state,
                x + sw3 + 12.0,
                y,
                sw3,
                "Interval",
                &interval_s,
                UiAction::CycleSamplingInterval,
                acc,
            );
            draw_setting_selector(
                gfx,
                state,
                x + (sw3 + 12.0) * 2.0,
                y,
                sw3,
                "Log",
                &state.settings.log_level.clone(),
                UiAction::CycleLogLevel,
                acc,
            );
            y += 32.0;

            gfx.draw_text(
                "Accent Palette",
                RectF::xywh(x, y, 120.0, 24.0),
                FontKind::Body,
                TEXT_PRIMARY,
                TextAlign::Left,
            );
            let mut ax = x + 124.0;
            for t in AccentTheme::ALL {
                let br = RectF::xywh(ax, y, 90.0, 24.0);
                draw_button(
                    gfx,
                    state,
                    br,
                    t.label(),
                    state.settings.accent_theme == t,
                    acc,
                );
                push_hit(state, br, UiAction::SetAccentTheme(t));
                ax += 98.0;
            }
        }
    }
}

// ============================================================================
// 4. CHECKUP — Reference B (Checkup All, Battery / Storage / RAM + Specs)
// ============================================================================

fn render_checkup(gfx: &mut GfxContext, state: &mut AppState, body: RectF, acc: Rgb) {
    let pad = 20.0;
    let x = body.left + pad;
    let w = body.width() - pad * 2.0;

    // Header row + Checkup All box
    gfx.draw_text(
        "Checkup",
        RectF::xywh(x, body.top + 10.0, 200.0, 20.0),
        FontKind::Section,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    let chk_all = RectF::xywh(x, body.top + 34.0, 126.0, 58.0);
    gfx.draw_nitro_panel(
        chk_all,
        if is_hovered(state, chk_all) {
            BG_CONTROL_HOVER
        } else {
            BG_PANEL_ALT
        },
        acc,
        false,
    );
    gfx.draw_text(
        "Checkup All",
        chk_all,
        FontKind::BodySemi,
        TEXT_PRIMARY,
        TextAlign::Center,
    );
    push_hit(state, chk_all, UiAction::RunCheckup);

    gfx.draw_text(
        "Inspects battery, storage capacity, and RAM utilization using real Windows APIs.",
        RectF::xywh(chk_all.right + 14.0, chk_all.top + 10.0, 420.0, 38.0),
        FontKind::Small,
        TEXT_SECONDARY,
        TextAlign::Left,
    );

    let ref_b = RectF::xywh(x + w - 120.0, body.top + 38.0, 120.0, 24.0);
    draw_button(gfx, state, ref_b, "Refresh Info", false, acc);
    push_hit(state, ref_b, UiAction::RefreshMetadata);

    let grid_y = body.top + 106.0;
    let grid_h = body.bottom - grid_y - 16.0;
    let left_w = (w * 0.61).max(380.0);
    let right_x = x + left_w + 16.0;
    let right_w = w - left_w - 16.0;

    // Left stack: Battery, Storage, RAM (Reference B)
    let gap = 12.0;
    let row_h = ((grid_h - gap * 2.0) / 3.0).max(118.0);

    // 1. Battery
    let bt = RectF::xywh(x, grid_y, left_w, row_h);
    gfx.draw_nitro_panel(bt, BG_PANEL, BORDER, true);
    let batt_health_pct = state
        .latest
        .as_ref()
        .and_then(|s| s.battery.health_percent());
    let batt_status_lbl = match batt_health_pct {
        Some(h) if h >= 80.0 => "Good",
        Some(h) if h >= 60.0 => "Fair",
        Some(_) => "Wear Detected",
        None => {
            if state.latest.as_ref().is_some_and(|s| s.battery.present) {
                "Present"
            } else {
                "Unavailable"
            }
        }
    };
    let batt_checked = state.last_check_battery.clone();
    draw_checkup_header(
        gfx,
        state,
        bt,
        "Battery",
        batt_status_lbl,
        batt_checked.as_deref(),
        "battery",
        acc,
    );
    let b_pct = state
        .latest
        .as_ref()
        .and_then(|s| s.battery.percent)
        .unwrap_or(0);
    let b_cyc = state
        .latest
        .as_ref()
        .and_then(|s| s.battery.cycle_count)
        .map(|c| c.to_string())
        .unwrap_or_else(|| "N/A".into());
    let b_full = state
        .latest
        .as_ref()
        .and_then(|s| s.battery.full_charge_capacity_mwh)
        .map(|m| format!("{m} mWh"))
        .unwrap_or_else(|| "N/A".into());
    let b_des = state
        .latest
        .as_ref()
        .and_then(|s| s.battery.design_capacity_mwh)
        .map(|m| format!("{m} mWh"))
        .unwrap_or_else(|| "Not exposed".into());
    let mx = bt.left + left_w * 0.42;
    let mw = bt.right - mx - 16.0;
    draw_progress_bar(
        gfx,
        mx,
        bt.top + 32.0,
        mw,
        "Battery Power",
        b_pct as f32 / 100.0,
        &format!("{b_pct}%"),
        acc,
    );
    draw_kv_mini(
        gfx,
        mx,
        bt.top + 66.0,
        mw,
        "Cycle count",
        &b_cyc,
        TEXT_PRIMARY,
    );
    draw_kv_mini(
        gfx,
        mx,
        bt.top + 84.0,
        mw,
        "Full charge",
        &b_full,
        TEXT_PRIMARY,
    );
    draw_kv_mini(
        gfx,
        mx,
        bt.top + 102.0,
        mw,
        "Design cap.",
        &b_des,
        TEXT_MUTED,
    );

    // 2. Storage (real GetDiskFreeSpaceExW)
    let st_r = RectF::xywh(x, grid_y + row_h + gap, left_w, row_h);
    gfx.draw_nitro_panel(st_r, BG_PANEL, BORDER, true);
    let drv_model = state
        .system_info
        .storage
        .first()
        .map(|d| d.model.clone())
        .unwrap_or_else(|| "System Drive (C:\\)".into());
    let drv_health = state
        .system_info
        .storage
        .first()
        .map(|d| {
            let s = d.health_status.trim();
            if s.is_empty() || s.eq_ignore_ascii_case("unknown") {
                "Capacity OK".into()
            } else {
                s.to_string()
            }
        })
        .unwrap_or_else(|| "Capacity Only".into());
    let stor_checked = state.last_check_storage.clone();
    draw_checkup_header(
        gfx,
        state,
        st_r,
        &drv_model,
        &drv_health,
        stor_checked.as_deref(),
        "storage",
        acc,
    );
    let (used_frac, cap_txt) = if let Some((free_gb, total_gb)) = state.system_drive_space {
        let used = (total_gb - free_gb).max(0.0);
        (
            (used / total_gb.max(1.0)) as f32,
            format!("{free_gb:.1} GB free / {total_gb:.0} GB total"),
        )
    } else {
        (0.0, "Volume size unavailable".into())
    };
    let drv_meta = state
        .system_info
        .storage
        .first()
        .map(|d| {
            let smart_note = if d.health_status.trim().is_empty() {
                "SMART unavailable"
            } else {
                d.health_status.as_str()
            };
            format!(
                "{}  •  FW {}  •  {}",
                d.interface_type, d.firmware, smart_note
            )
        })
        .unwrap_or_else(|| "SMART diagnostics unavailable".into());
    draw_progress_bar(
        gfx,
        mx,
        st_r.top + 32.0,
        mw,
        "C:\\",
        used_frac,
        &cap_txt,
        acc,
    );
    draw_kv_mini(
        gfx,
        mx,
        st_r.top + 72.0,
        mw,
        "Interface",
        &drv_meta,
        TEXT_SECONDARY,
    );

    // 3. RAM
    let rm = RectF::xywh(x, grid_y + (row_h + gap) * 2.0, left_w, row_h);
    gfx.draw_nitro_panel(rm, BG_PANEL, BORDER, true);
    let ram_status_lbl = if state.latest.is_some() {
        "OK"
    } else {
        "Unavailable"
    };
    let ram_checked = state.last_check_ram.clone();
    draw_checkup_header(
        gfx,
        state,
        rm,
        "RAM",
        ram_status_lbl,
        ram_checked.as_deref(),
        "ram",
        acc,
    );
    let ram_pct = state
        .latest
        .as_ref()
        .map(|s| s.ram_usage_pct)
        .unwrap_or(0.0);
    let ram_used = state
        .latest
        .as_ref()
        .map(|s| s.ram_used_mb / 1024.0)
        .unwrap_or(0.0);
    let ram_tot = state
        .latest
        .as_ref()
        .map(|s| s.ram_total_mb / 1024.0)
        .unwrap_or(0.0);
    let ram_spd = state
        .latest
        .as_ref()
        .and_then(|s| s.ram_freq_mhz)
        .map(|f| format!("{f:.0} MHz"))
        .unwrap_or_else(|| "N/A".into());
    draw_progress_bar(
        gfx,
        mx,
        rm.top + 32.0,
        mw,
        "RAM Usage",
        ram_pct / 100.0,
        &format!("{ram_used:.1} / {ram_tot:.1} GB ({ram_pct:.1}%)"),
        acc,
    );
    draw_kv_mini(
        gfx,
        mx,
        rm.top + 72.0,
        mw,
        "Memory Speed",
        &ram_spd,
        TEXT_PRIMARY,
    );

    // Right column: System Specs + Capabilities + Honest Diagnostic Note
    let sp_h = (grid_h * 0.56).max(190.0);
    let sp = RectF::xywh(right_x, grid_y, right_w, sp_h);
    gfx.draw_nitro_panel(sp, BG_PANEL, BORDER, false);
    gfx.draw_text(
        "System Specifications",
        RectF::xywh(sp.left + 12.0, sp.top + 8.0, right_w - 24.0, 18.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    gfx.draw_line(
        sp.left + 12.0,
        sp.top + 28.0,
        sp.right - 12.0,
        sp.top + 28.0,
        BORDER,
        1.0,
    );
    let si = &state.system_info;
    let sw = right_w - 24.0;
    let mut sy = sp.top + 36.0;
    draw_kv_mini(
        gfx,
        sp.left + 12.0,
        sy,
        sw,
        "Model",
        if si.model.is_empty() { "--" } else { &si.model },
        TEXT_PRIMARY,
    );
    sy += 21.0;
    draw_kv_mini(
        gfx,
        sp.left + 12.0,
        sy,
        sw,
        "BIOS",
        if si.bios_version.is_empty() {
            "--"
        } else {
            &si.bios_version
        },
        TEXT_PRIMARY,
    );
    sy += 21.0;
    draw_kv_mini(
        gfx,
        sp.left + 12.0,
        sy,
        sw,
        "CPU",
        if si.cpu_name.is_empty() {
            "--"
        } else {
            &si.cpu_name
        },
        TEXT_PRIMARY,
    );
    sy += 21.0;
    let gpu_s = si
        .gpus
        .iter()
        .find(|g| g.is_discrete)
        .or_else(|| si.gpus.first())
        .map(|g| g.name.as_str())
        .unwrap_or("--");
    draw_kv_mini(gfx, sp.left + 12.0, sy, sw, "GPU", gpu_s, TEXT_PRIMARY);
    sy += 21.0;
    let os_s = if si.os_build.is_empty() {
        "--".into()
    } else {
        format!("Build {}", si.os_build)
    };
    draw_kv_mini(gfx, sp.left + 12.0, sy, sw, "OS", &os_s, TEXT_PRIMARY);
    sy += 21.0;
    draw_kv_mini(
        gfx,
        sp.left + 12.0,
        sy,
        sw,
        "Display",
        if si.display_resolution.is_empty() {
            "--"
        } else {
            &si.display_resolution
        },
        TEXT_PRIMARY,
    );
    sy += 21.0;
    let ram_m = si
        .memory
        .first()
        .map(|m| {
            format!(
                "{} {:.0}GB @ {}MT/s",
                m.manufacturer, si.total_memory_gb, m.speed_mhz
            )
        })
        .unwrap_or_else(|| "--".into());
    draw_kv_mini(gfx, sp.left + 12.0, sy, sw, "Memory", &ram_m, TEXT_PRIMARY);

    let nt_y = sp.bottom + 12.0;
    let nt_h = (grid_y + grid_h - nt_y).max(100.0);
    let nt = RectF::xywh(right_x, nt_y, right_w, nt_h);
    gfx.draw_nitro_panel(nt, BG_PANEL, BORDER, false);
    gfx.draw_text(
        "Capabilities & Notice",
        RectF::xywh(nt.left + 12.0, nt.top + 8.0, right_w - 24.0, 18.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    gfx.draw_line(
        nt.left + 12.0,
        nt.top + 28.0,
        nt.right - 12.0,
        nt.top + 28.0,
        BORDER,
        1.0,
    );
    let mut cy = nt.top + 35.0;
    draw_cap_line(
        gfx,
        nt.left + 12.0,
        cy,
        sw,
        "CPU/SYS Telemetry",
        state.capabilities.telemetry_cpu,
    );
    cy += 18.0;
    draw_cap_line(
        gfx,
        nt.left + 12.0,
        cy,
        sw,
        "GPU Telemetry",
        state.capabilities.telemetry_gpu,
    );
    cy += 18.0;
    draw_cap_line(
        gfx,
        nt.left + 12.0,
        cy,
        sw,
        "Fan Control",
        state.capabilities.fan_control,
    );
    cy += 18.0;
    draw_cap_line(
        gfx,
        nt.left + 12.0,
        cy,
        sw,
        "GPU Overclocking",
        state.capabilities.gpu_overclocking,
    );
    cy += 20.0;
    gfx.draw_text(
        "Read-only diagnostics — no destructive cleanup or fake repairs.",
        RectF::xywh(nt.left + 12.0, cy, sw, 18.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Left,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_checkup_header(
    gfx: &mut GfxContext,
    state: &mut AppState,
    r: RectF,
    title: &str,
    status: &str,
    last_checked: Option<&str>,
    component: &'static str,
    acc: Rgb,
) {
    gfx.fill_rect(RectF::xywh(r.left, r.top, r.width(), 24.0), BG_PANEL_ALT);
    gfx.draw_line(r.left, r.top + 24.0, r.right, r.top + 24.0, BORDER, 1.0);
    gfx.draw_text(
        title,
        RectF::xywh(r.left + 12.0, r.top + 2.0, r.width() - 24.0, 20.0),
        FontKind::BodySemi,
        acc,
        TextAlign::Left,
    );

    gfx.draw_text(
        status,
        RectF::xywh(r.left + 14.0, r.top + 32.0, 140.0, 22.0),
        FontKind::ValueMd,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    let chk_b = RectF::xywh(r.left + 14.0, r.top + 60.0, 108.0, 26.0);
    draw_button(gfx, state, chk_b, "Check", false, acc);
    push_hit(state, chk_b, UiAction::CheckComponent(component));

    let lc = last_checked
        .map(|s| format!("Last checked: {s}"))
        .unwrap_or_else(|| "Last checked: --".into());
    gfx.draw_text(
        &lc,
        RectF::xywh(r.left + 14.0, r.bottom - 24.0, r.width() * 0.4, 18.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Left,
    );
}

// ============================================================================
// 5. MONITORING — Reference A (Left GPU + CPU, Right System + Network)
// ============================================================================

fn render_monitoring(gfx: &mut GfxContext, state: &mut AppState, body: RectF, acc: Rgb) {
    let pad = 18.0;
    let x = body.left + pad;
    let w = body.width() - pad * 2.0;

    // Compact top header + window controls
    gfx.draw_text(
        "Monitoring",
        RectF::xywh(x, body.top + 10.0, 120.0, 24.0),
        FontKind::Section,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    let mut cx = x + 116.0;
    for tw in TimeWindow::ALL {
        let br = RectF::xywh(cx, body.top + 10.0, 38.0, 24.0);
        draw_button(gfx, state, br, tw.label(), state.time_window == tw, acc);
        push_hit(state, br, UiAction::SelectTimeWindow(tw));
        cx += 44.0;
    }
    let exp_b = RectF::xywh(x + w - 78.0, body.top + 10.0, 78.0, 24.0);
    let clr_b = RectF::xywh(exp_b.left - 54.0, body.top + 10.0, 48.0, 24.0);
    let pau_b = RectF::xywh(clr_b.left - 62.0, body.top + 10.0, 56.0, 24.0);
    draw_button(
        gfx,
        state,
        pau_b,
        if state.history_paused {
            "Resume"
        } else {
            "Pause"
        },
        state.history_paused,
        AMBER,
    );
    draw_button(gfx, state, clr_b, "Clear", false, CRIMSON);
    draw_button(gfx, state, exp_b, "Export CSV", false, acc);
    push_hit(state, pau_b, UiAction::TogglePauseHistory);
    push_hit(state, clr_b, UiAction::ClearHistory);
    push_hit(state, exp_b, UiAction::ExportCsv);

    let top_y = body.top + 44.0;
    let grid_h = body.bottom - top_y - 14.0;
    let gap = 14.0;
    let left_w = ((w - gap) * 0.50).max(260.0);
    let right_x = x + left_w + gap;
    let right_w = w - left_w - gap;
    let sub_h = (grid_h - gap) * 0.5;

    let hist = state.visible_history().to_vec();
    let tsuf = state.settings.temperature_unit.suffix();

    // --- Left Top: GPU Panel ---
    let gp = RectF::xywh(x, top_y, left_w, sub_h);
    gfx.draw_nitro_panel(gp, BG_PANEL, BORDER, true);
    let gpu_name = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .map(|g| g.name.as_str())
        .or_else(|| state.system_info.gpus.first().map(|g| g.name.as_str()))
        .unwrap_or("GPU")
        .to_string();
    let g_temp = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .and_then(|g| g.temperature_c);
    let g_use = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .and_then(|g| g.usage_pct);
    let g_rpm = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu_fan_rpm)
        .map(|v| format!("{v}"))
        .unwrap_or_else(|| "--".into());
    let g_clk = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .and_then(|g| g.clock_mhz)
        .map(|v| format!("{v}"))
        .unwrap_or_else(|| "--".into());
    let g_pwr = state
        .latest
        .as_ref()
        .and_then(|s| s.gpu.as_ref())
        .and_then(|g| g.power_watts)
        .map(|v| format!("{v:.1} W"))
        .unwrap_or_else(|| "--".into());

    draw_mon_device_panel(
        gfx,
        state,
        gp,
        "GPU",
        &gpu_name,
        g_temp,
        g_use,
        tsuf,
        &g_rpm,
        &g_clk,
        Some(&g_pwr),
        &hist,
        |p| p.gpu_temp_c,
        |p| p.gpu_usage_pct,
        true,
    );

    // --- Left Bottom: CPU Panel ---
    let cp = RectF::xywh(x, top_y + sub_h + gap, left_w, sub_h);
    gfx.draw_nitro_panel(cp, BG_PANEL, BORDER, true);
    let cpu_name = if state.system_info.cpu_name.is_empty() {
        "CPU".to_string()
    } else {
        state.system_info.cpu_name.clone()
    };
    let c_temp = state.latest.as_ref().and_then(|s| s.cpu_temp_c);
    let c_use = state.latest.as_ref().map(|s| s.cpu_usage_pct);
    let c_rpm = state
        .latest
        .as_ref()
        .and_then(|s| s.cpu_fan_rpm)
        .map(|v| format!("{v}"))
        .unwrap_or_else(|| "--".into());
    let c_clk = state
        .latest
        .as_ref()
        .and_then(|s| s.cpu_freq_mhz)
        .map(|v| format!("{v:.0}"))
        .unwrap_or_else(|| "--".into());

    draw_mon_device_panel(
        gfx,
        state,
        cp,
        "CPU",
        &cpu_name,
        c_temp,
        c_use,
        tsuf,
        &c_rpm,
        &c_clk,
        None,
        &hist,
        |p| p.cpu_temp_c,
        |p| Some(p.cpu_usage_pct),
        false,
    );

    // --- Right Tall: System Panel (Temp + RAM + Ethernet + Wi-Fi) ---
    let sp = RectF::xywh(right_x, top_y, right_w, grid_h);
    gfx.draw_nitro_panel(sp, BG_PANEL, BORDER, true);
    gfx.draw_text(
        "Temperature",
        RectF::xywh(sp.left + 14.0, sp.top + 10.0, 120.0, 16.0),
        FontKind::Small,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        "System",
        RectF::xywh(sp.right - 110.0, sp.top + 8.0, 96.0, 20.0),
        FontKind::Title,
        TEXT_PRIMARY,
        TextAlign::Right,
    );
    let s_temp = state.latest.as_ref().and_then(|s| s.sys_temp_c);
    let s_tnum = state.format_temp_num(s_temp);
    gfx.draw_text(
        &s_tnum,
        RectF::xywh(sp.right - 84.0, sp.top + 30.0, 70.0, 32.0),
        FontKind::ValueXl,
        CRIMSON,
        TextAlign::Right,
    );
    gfx.draw_text(
        tsuf,
        RectF::xywh(sp.right - 36.0, sp.top + 60.0, 24.0, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Right,
    );

    let s_chart = RectF::xywh(sp.left + 14.0, sp.top + 34.0, right_w - 94.0, 98.0);
    draw_thin_chart_bg(gfx, s_chart);
    if hist.len() >= 2 {
        gfx.draw_series_points(s_chart, &hist, 25.0, 100.0, CRIMSON, 1.8, |p| p.sys_temp_c);
    } else {
        gfx.draw_text(
            "Waiting for telemetry samples...",
            s_chart,
            FontKind::Tiny,
            TEXT_MUTED,
            TextAlign::Center,
        );
    }
    let (smin, smax) = min_max(&hist, |p| p.sys_temp_c);
    gfx.draw_text(
        &format!("Min : {smin}  Max : {smax}"),
        RectF::xywh(s_chart.left, s_chart.bottom + 3.0, s_chart.width(), 14.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Right,
    );

    let mut sy = s_chart.bottom + 26.0;
    gfx.draw_line(sp.left + 14.0, sy, sp.right - 14.0, sy, BORDER, 1.0);
    sy += 10.0;
    gfx.draw_text(
        "RAM",
        RectF::xywh(sp.left + 14.0, sy, 80.0, 16.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    sy += 20.0;
    let ram_freq = state
        .latest
        .as_ref()
        .and_then(|s| s.ram_freq_mhz)
        .map(|f| format!("{f:.0}"))
        .unwrap_or_else(|| "--".into());
    let ram_used = state
        .latest
        .as_ref()
        .map(|s| format!("{:.1}", s.ram_used_mb / 1024.0))
        .unwrap_or_else(|| "--".into());
    let ram_pct = state
        .latest
        .as_ref()
        .map(|s| format!("({:.1}%)", s.ram_usage_pct))
        .unwrap_or_default();
    draw_dual_metric(
        gfx,
        sp.left + 14.0,
        sy,
        right_w - 28.0,
        "Frequency",
        &ram_freq,
        "MHz",
        "Usage",
        &format!("{ram_used} GB {ram_pct}"),
        "",
    );
    sy += 48.0;

    gfx.draw_line(sp.left + 14.0, sy, sp.right - 14.0, sy, BORDER, 1.0);
    sy += 10.0;
    gfx.draw_text(
        "Ethernet",
        RectF::xywh(sp.left + 14.0, sy, 100.0, 16.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    sy += 20.0;
    let ed = state
        .latest
        .as_ref()
        .map(|s| format!("{:.1}", s.eth_down_kbps))
        .unwrap_or_else(|| "--".into());
    let eu = state
        .latest
        .as_ref()
        .map(|s| format!("{:.1}", s.eth_up_kbps))
        .unwrap_or_else(|| "--".into());
    draw_dual_metric(
        gfx,
        sp.left + 14.0,
        sy,
        right_w - 28.0,
        "Download",
        &ed,
        "Kbps",
        "Upload",
        &eu,
        "Kbps",
    );
    sy += 48.0;

    gfx.draw_line(sp.left + 14.0, sy, sp.right - 14.0, sy, BORDER, 1.0);
    sy += 10.0;
    gfx.draw_text(
        "Wi-Fi",
        RectF::xywh(sp.left + 14.0, sy, 100.0, 16.0),
        FontKind::Section,
        acc,
        TextAlign::Left,
    );
    sy += 20.0;
    let wd = state
        .latest
        .as_ref()
        .map(|s| format!("{:.1}", s.wifi_down_kbps))
        .unwrap_or_else(|| "--".into());
    let wu = state
        .latest
        .as_ref()
        .map(|s| format!("{:.1}", s.wifi_up_kbps))
        .unwrap_or_else(|| "--".into());
    draw_dual_metric(
        gfx,
        sp.left + 14.0,
        sy,
        right_w - 28.0,
        "Download",
        &wd,
        "Kbps",
        "Upload",
        &wu,
        "Kbps",
    );

    // Hover crosshair inspection on the primary GPU/CPU chart bounds
    if let (Some((hx, hy)), Some(bounds)) = (state.hover_point, state.monitoring_chart_bounds) {
        if bounds.contains(hx, hy) && hist.len() >= 2 {
            let frac = ((hx - bounds.left) / bounds.width().max(1.0)).clamp(0.0, 1.0);
            let idx = ((hist.len() - 1) as f32 * frac).round() as usize;
            if let Some(pt) = hist.get(idx) {
                gfx.draw_line(hx, bounds.top, hx, bounds.bottom, TEXT_SECONDARY, 1.0);
                let tip = format!(
                    "CPU {}  {}%  •  GPU {}  {}",
                    pt.cpu_temp_c
                        .map(|t| format!("{t:.0}°"))
                        .unwrap_or_else(|| "--".into()),
                    format!("{:.0}", pt.cpu_usage_pct),
                    pt.gpu_temp_c
                        .map(|t| format!("{t:.0}°"))
                        .unwrap_or_else(|| "--".into()),
                    pt.gpu_usage_pct
                        .map(|u| format!("{u:.0}%"))
                        .unwrap_or_else(|| "--".into()),
                );
                let tr = RectF::xywh(
                    (hx + 8.0).min(bounds.right - 220.0),
                    bounds.top + 4.0,
                    214.0,
                    20.0,
                );
                gfx.fill_rect(tr, BG_NAV);
                gfx.draw_rect(tr, acc, 1.0);
                gfx.draw_text(&tip, tr, FontKind::Tiny, TEXT_PRIMARY, TextAlign::Center);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_mon_device_panel<FT, FU>(
    gfx: &mut GfxContext,
    state: &mut AppState,
    pr: RectF,
    tag: &str,
    model: &str,
    temp_c: Option<f32>,
    usage_pct: Option<f32>,
    tsuf: &str,
    rpm: &str,
    clk: &str,
    power_opt: Option<&str>,
    hist: &[TelemetryPoint],
    ext_t: FT,
    ext_u: FU,
    is_primary: bool,
) where
    FT: Fn(&TelemetryPoint) -> Option<f32>,
    FU: Fn(&TelemetryPoint) -> Option<f32>,
{
    gfx.draw_text(
        model,
        RectF::xywh(pr.left + 14.0, pr.top + 8.0, pr.width() - 96.0, 18.0),
        FontKind::Small,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        "Temperature / Usage",
        RectF::xywh(pr.left + 14.0, pr.top + 26.0, 180.0, 14.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Left,
    );
    gfx.draw_text(
        tag,
        RectF::xywh(pr.right - 78.0, pr.top + 6.0, 64.0, 22.0),
        FontKind::Title,
        TEXT_PRIMARY,
        TextAlign::Right,
    );

    let t_str = state.format_temp_num(temp_c);
    let u_str = usage_pct
        .map(|u| format!("{u:.0}"))
        .unwrap_or_else(|| "--".into());
    gfx.draw_text(
        &t_str,
        RectF::xywh(pr.right - 78.0, pr.top + 32.0, 64.0, 32.0),
        FontKind::ValueXl,
        CRIMSON,
        TextAlign::Right,
    );
    gfx.draw_text(
        tsuf,
        RectF::xywh(pr.right - 34.0, pr.top + 63.0, 22.0, 12.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Right,
    );
    gfx.draw_text(
        &u_str,
        RectF::xywh(pr.right - 78.0, pr.top + 76.0, 64.0, 28.0),
        FontKind::ValueLg,
        AMBER,
        TextAlign::Right,
    );
    gfx.draw_text(
        "%",
        RectF::xywh(pr.right - 34.0, pr.top + 104.0, 22.0, 12.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Right,
    );

    let chart = RectF::xywh(
        pr.left + 14.0,
        pr.top + 46.0,
        pr.width() - 94.0,
        (pr.height() - 110.0).max(56.0),
    );
    draw_thin_chart_bg(gfx, chart);
    if hist.len() >= 2 {
        gfx.draw_series_points(chart, hist, 25.0, 100.0, CRIMSON, 1.7, &ext_t);
        gfx.draw_series_points(chart, hist, 0.0, 100.0, AMBER, 1.4, ext_u);
    } else {
        gfx.draw_text(
            "Waiting for telemetry samples...",
            chart,
            FontKind::Tiny,
            TEXT_MUTED,
            TextAlign::Center,
        );
    }
    if is_primary {
        state.monitoring_chart_bounds = Some(chart);
    }

    let (tmin, tmax) = min_max(hist, &ext_t);
    gfx.draw_text(
        &format!("Min : {tmin}  Max : {tmax}"),
        RectF::xywh(chart.left, chart.bottom + 2.0, chart.width(), 14.0),
        FontKind::Tiny,
        TEXT_MUTED,
        TextAlign::Right,
    );

    let by = pr.bottom - 42.0;
    gfx.draw_text(
        "Fan speed",
        RectF::xywh(pr.left + 14.0, by, 80.0, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        &format!("{rpm} RPM"),
        RectF::xywh(pr.left + 14.0, by + 14.0, 96.0, 20.0),
        FontKind::ValueMd,
        TEXT_PRIMARY,
        TextAlign::Left,
    );

    gfx.draw_text(
        "Frequency",
        RectF::xywh(pr.left + 124.0, by, 80.0, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        &format!("{clk} MHz"),
        RectF::xywh(pr.left + 124.0, by + 14.0, 106.0, 20.0),
        FontKind::ValueMd,
        TEXT_PRIMARY,
        TextAlign::Left,
    );

    if let Some(pw) = power_opt {
        gfx.draw_text(
            "Power",
            RectF::xywh(pr.left + 240.0, by, 80.0, 14.0),
            FontKind::Tiny,
            TEXT_SECONDARY,
            TextAlign::Left,
        );
        gfx.draw_text(
            pw,
            RectF::xywh(pr.left + 240.0, by + 14.0, 88.0, 20.0),
            FontKind::ValueMd,
            AMBER,
            TextAlign::Left,
        );
    }
}

// ============================================================================
// Startup Splash (official RustSense logo, app-level only)
// ============================================================================

fn render_splash(gfx: &mut GfxContext, width: f32, height: f32) {
    gfx.fill_rect(RectF::xywh(0.0, 0.0, width, height), BG_CANVAS);
    let cx = width * 0.5;
    let cy = height * 0.44;
    gfx.draw_official_logo_hero(cx, cy, 184.0);
    gfx.draw_text(
        "RUSTSENSE",
        RectF::xywh(cx - 160.0, cy + 104.0, 320.0, 30.0),
        FontKind::Title,
        TEXT_PRIMARY,
        TextAlign::Center,
    );
    gfx.draw_text(
        &format!("v{}  •  Native Hardware Control", env!("CARGO_PKG_VERSION")),
        RectF::xywh(cx - 160.0, cy + 132.0, 320.0, 20.0),
        FontKind::Small,
        TEXT_SECONDARY,
        TextAlign::Center,
    );
    let bar = RectF::xywh(cx - 90.0, cy + 162.0, 180.0, 3.0);
    gfx.fill_rect(bar, BG_PANEL_ALT);
    gfx.fill_rect(
        RectF::xywh(bar.left, bar.top, bar.width() * 0.55, 3.0),
        ORANGE,
    );
}

// ============================================================================
// Compact Mode (380 × 420)
// ============================================================================

fn render_compact(gfx: &mut GfxContext, state: &mut AppState, width: f32, height: f32) {
    let acc = accent(state);
    gfx.fill_rect(RectF::xywh(0.0, 0.0, width, 38.0), BG_NAV);
    gfx.draw_line(0.0, 37.5, width, 37.5, BORDER, 1.0);
    gfx.draw_official_logo_nav(20.0, 19.0, 24.0);
    gfx.draw_text(
        "RUSTSENSE",
        RectF::xywh(38.0, 0.0, 120.0, 38.0),
        FontKind::Brand,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    let full_b = RectF::xywh(width - 80.0, 7.0, 68.0, 24.0);
    draw_button(gfx, state, full_b, "Full View", false, acc);
    push_hit(state, full_b, UiAction::ToggleCompact);

    let pad = 12.0;
    let w = width - pad * 2.0;
    let hw = (w - 8.0) * 0.5;
    let s = state.latest.as_ref();

    let cpu_r = RectF::xywh(pad, 48.0, hw, 120.0);
    gfx.draw_nitro_panel(cpu_r, BG_PANEL, BORDER, true);
    gfx.draw_text(
        "CPU",
        RectF::xywh(cpu_r.left + 10.0, cpu_r.top + 6.0, hw - 20.0, 16.0),
        FontKind::Tiny,
        acc,
        TextAlign::Left,
    );
    gfx.draw_text(
        &state.format_temp(s.and_then(|x| x.cpu_temp_c)),
        RectF::xywh(cpu_r.left + 10.0, cpu_r.top + 26.0, hw - 20.0, 30.0),
        FontKind::ValueLg,
        CRIMSON,
        TextAlign::Left,
    );
    let c_use = s
        .map(|x| format!("{:.0}%", x.cpu_usage_pct))
        .unwrap_or_else(|| "--".into());
    let c_rpm = s
        .and_then(|x| x.cpu_fan_rpm)
        .map(|v| format!("{v} RPM"))
        .unwrap_or_else(|| "--".into());
    gfx.draw_text(
        &format!("Usage: {c_use}"),
        RectF::xywh(cpu_r.left + 10.0, cpu_r.top + 66.0, hw - 20.0, 18.0),
        FontKind::Small,
        AMBER,
        TextAlign::Left,
    );
    gfx.draw_text(
        &format!("Fan: {c_rpm}"),
        RectF::xywh(cpu_r.left + 10.0, cpu_r.top + 88.0, hw - 20.0, 18.0),
        FontKind::Small,
        TEXT_SECONDARY,
        TextAlign::Left,
    );

    let gpu_r = RectF::xywh(pad + hw + 8.0, 48.0, hw, 120.0);
    gfx.draw_nitro_panel(gpu_r, BG_PANEL, BORDER, true);
    gfx.draw_text(
        "GPU",
        RectF::xywh(gpu_r.left + 10.0, gpu_r.top + 6.0, hw - 20.0, 16.0),
        FontKind::Tiny,
        acc,
        TextAlign::Left,
    );
    gfx.draw_text(
        &state.format_temp(s.and_then(|x| x.gpu.as_ref()).and_then(|g| g.temperature_c)),
        RectF::xywh(gpu_r.left + 10.0, gpu_r.top + 26.0, hw - 20.0, 30.0),
        FontKind::ValueLg,
        CRIMSON,
        TextAlign::Left,
    );
    let g_use = s
        .and_then(|x| x.gpu.as_ref())
        .and_then(|g| g.usage_pct)
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|| "--".into());
    let g_rpm = s
        .and_then(|x| x.gpu_fan_rpm)
        .map(|v| format!("{v} RPM"))
        .unwrap_or_else(|| "--".into());
    gfx.draw_text(
        &format!("Usage: {g_use}"),
        RectF::xywh(gpu_r.left + 10.0, gpu_r.top + 66.0, hw - 20.0, 18.0),
        FontKind::Small,
        AMBER,
        TextAlign::Left,
    );
    gfx.draw_text(
        &format!("Fan: {g_rpm}"),
        RectF::xywh(gpu_r.left + 10.0, gpu_r.top + 88.0, hw - 20.0, 18.0),
        FontKind::Small,
        TEXT_SECONDARY,
        TextAlign::Left,
    );

    let mid = RectF::xywh(pad, 178.0, w, 86.0);
    gfx.draw_nitro_panel(mid, BG_PANEL, BORDER, false);
    let ram = s
        .map(|x| {
            format!(
                "{:.1} / {:.1} GB ({:.0}%)",
                x.ram_used_mb / 1024.0,
                x.ram_total_mb / 1024.0,
                x.ram_usage_pct
            )
        })
        .unwrap_or_else(|| "--".into());
    let pwr = s
        .map(|x| {
            if x.battery.ac_online {
                "AC Online"
            } else {
                "On Battery"
            }
        })
        .unwrap_or("--");
    let prof = if state.active_profile.is_empty() {
        "Daily Use"
    } else {
        state.active_profile.as_str()
    };
    draw_kv_mini(
        gfx,
        mid.left + 12.0,
        mid.top + 10.0,
        w - 24.0,
        "RAM",
        &ram,
        TEXT_PRIMARY,
    );
    draw_kv_mini(
        gfx,
        mid.left + 12.0,
        mid.top + 32.0,
        w - 24.0,
        "Profile",
        prof,
        acc,
    );
    draw_kv_mini(
        gfx,
        mid.left + 12.0,
        mid.top + 54.0,
        w - 24.0,
        "Power",
        pwr,
        GREEN,
    );

    // Quick Fan Mode buttons
    let bw = (w - 16.0) / 3.0;
    let fy = 276.0;
    for (i, (lbl, m)) in [
        ("Auto", FanMode::Auto),
        ("Max", FanMode::Max),
        ("Custom", FanMode::Custom),
    ]
    .iter()
    .enumerate()
    {
        let br = RectF::xywh(pad + i as f32 * (bw + 8.0), fy, bw, 32.0);
        draw_button(gfx, state, br, lbl, state.fan_state.mode == *m, acc);
        push_hit(state, br, UiAction::SetFanMode(*m));
    }

    render_status_bar(
        gfx,
        state,
        RectF::xywh(0.0, height - STATUS_BAR_HEIGHT, width, STATUS_BAR_HEIGHT),
    );
}

// ============================================================================
// Shared UI Helpers
// ============================================================================

fn push_hit(state: &mut AppState, rect: RectF, action: UiAction) {
    state.hitboxes.push(HitBox { rect, action });
}

fn is_hovered(state: &AppState, rect: RectF) -> bool {
    state.hover_point.is_some_and(|(x, y)| rect.contains(x, y))
}

fn draw_button(
    gfx: &mut GfxContext,
    state: &AppState,
    rect: RectF,
    label: &str,
    active: bool,
    acc: Rgb,
) {
    let hov = is_hovered(state, rect);
    let fill = if active {
        ORANGE_DEEP
    } else if hov {
        BG_CONTROL_HOVER
    } else {
        BG_CONTROL
    };
    let border = if active {
        acc
    } else if hov {
        BORDER_STRONG
    } else {
        BORDER
    };
    gfx.fill_rect(rect, fill);
    gfx.draw_rect(rect, border, 1.0);
    gfx.draw_text(
        label,
        rect,
        if active {
            FontKind::Small
        } else {
            FontKind::Small
        },
        if active {
            TEXT_PRIMARY
        } else if hov {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        },
        TextAlign::Center,
    );
}

fn draw_kv_mini(gfx: &mut GfxContext, x: f32, y: f32, w: f32, k: &str, v: &str, val_col: Rgb) {
    gfx.draw_text(
        k,
        RectF::xywh(x, y, w * 0.42, 18.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        v,
        RectF::xywh(x + w * 0.36, y, w * 0.64, 18.0),
        FontKind::Small,
        val_col,
        TextAlign::Right,
    );
}

fn draw_progress_bar(
    gfx: &mut GfxContext,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    frac: f32,
    right_txt: &str,
    acc: Rgb,
) {
    gfx.draw_text(
        label,
        RectF::xywh(x, y, w * 0.45, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        right_txt,
        RectF::xywh(x + w * 0.40, y, w * 0.60, 14.0),
        FontKind::Tiny,
        TEXT_PRIMARY,
        TextAlign::Right,
    );
    let bar = RectF::xywh(x, y + 18.0, w, 7.0);
    gfx.fill_rect(bar, BG_CANVAS);
    gfx.draw_rect(bar, BORDER, 0.7);
    let f = frac.clamp(0.0, 1.0);
    gfx.fill_rect(RectF::xywh(bar.left, bar.top, bar.width() * f, 7.0), acc);
}

fn draw_thin_chart_bg(gfx: &mut GfxContext, r: RectF) {
    gfx.fill_rect(r, BG_CANVAS);
    gfx.draw_rect(r, BORDER, 0.8);
    for k in 1..4 {
        let ly = r.top + (k as f32 / 4.0) * r.height();
        gfx.draw_line(r.left, ly, r.right, ly, BG_PANEL_ALT, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dual_metric(
    gfx: &mut GfxContext,
    x: f32,
    y: f32,
    w: f32,
    l1: &str,
    v1: &str,
    u1: &str,
    l2: &str,
    v2: &str,
    u2: &str,
) {
    let hw = w * 0.5;
    gfx.draw_text(
        l1,
        RectF::xywh(x, y, hw, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        &format!("{v1} {u1}"),
        RectF::xywh(x, y + 15.0, hw, 22.0),
        FontKind::ValueMd,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        l2,
        RectF::xywh(x + hw, y, hw, 14.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        &format!("{v2} {u2}"),
        RectF::xywh(x + hw, y + 15.0, hw, 22.0),
        FontKind::ValueMd,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_toggle_row(
    gfx: &mut GfxContext,
    state: &mut AppState,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    desc: &str,
    on: bool,
    action: UiAction,
    acc: Rgb,
) {
    gfx.draw_text(
        title,
        RectF::xywh(x, y, w - 64.0, 20.0),
        FontKind::BodySemi,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        desc,
        RectF::xywh(x, y + 20.0, w - 64.0, 18.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );

    let sw = RectF::xywh(x + w - 44.0, y + 8.0, 42.0, 22.0);
    gfx.fill_round_rect(sw, 11.0, if on { acc } else { BG_CONTROL });
    gfx.draw_round_rect(sw, 11.0, if on { acc } else { BORDER_STRONG }, 1.0);
    let kx = if on { sw.right - 19.0 } else { sw.left + 3.0 };
    gfx.fill_round_rect(RectF::xywh(kx, sw.top + 3.0, 16.0, 16.0), 8.0, TEXT_PRIMARY);
    push_hit(state, sw, action);
}

#[allow(clippy::too_many_arguments)]
fn draw_setting_selector(
    gfx: &mut GfxContext,
    state: &mut AppState,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    value: &str,
    action: UiAction,
    acc: Rgb,
) {
    gfx.draw_text(
        label,
        RectF::xywh(x, y, w - 130.0, 26.0),
        FontKind::Body,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    let br = RectF::xywh(x + w - 118.0, y, 118.0, 26.0);
    draw_button(gfx, state, br, value, false, acc);
    push_hit(state, br, action);
}

fn draw_info_note(gfx: &mut GfxContext, r: RectF, title: &str, body: &str, accent_col: Rgb) {
    gfx.fill_rect(r, BG_PANEL_ALT);
    gfx.fill_rect(RectF::xywh(r.left, r.top, 3.0, r.height()), accent_col);
    gfx.draw_rect(r, BORDER, 0.8);
    gfx.draw_text(
        title,
        RectF::xywh(r.left + 12.0, r.top + 8.0, r.width() - 22.0, 18.0),
        FontKind::Small,
        accent_col,
        TextAlign::Left,
    );
    gfx.draw_text(
        body,
        RectF::xywh(
            r.left + 12.0,
            r.top + 28.0,
            r.width() - 22.0,
            r.height() - 34.0,
        ),
        FontKind::TinyWrap,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
}

fn draw_status_row(
    gfx: &mut GfxContext,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    status: FeatureStatus,
    note: &str,
) {
    let col = match status {
        FeatureStatus::HardwareVerified => GREEN,
        FeatureStatus::Supported => AMBER,
        FeatureStatus::SoftwareManaged => ORANGE,
        FeatureStatus::Simulated => AMBER,
        FeatureStatus::Unsupported => CRIMSON,
        FeatureStatus::Unknown => TEXT_MUTED,
    };
    gfx.draw_text(
        label,
        RectF::xywh(x, y, 150.0, 20.0),
        FontKind::Small,
        TEXT_PRIMARY,
        TextAlign::Left,
    );
    let b = RectF::xywh(x + 154.0, y + 1.0, 82.0, 18.0);
    gfx.fill_rect_a(b, col, 0.16);
    gfx.draw_rect(b, col, 0.9);
    gfx.draw_text(status.label(), b, FontKind::Tiny, col, TextAlign::Center);
    gfx.draw_text(
        note,
        RectF::xywh(x + 246.0, y, (w - 246.0).max(80.0), 20.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
}

fn draw_cap_line(gfx: &mut GfxContext, x: f32, y: f32, w: f32, label: &str, status: FeatureStatus) {
    let col = match status {
        FeatureStatus::HardwareVerified => GREEN,
        FeatureStatus::Supported => AMBER,
        FeatureStatus::SoftwareManaged => ORANGE,
        FeatureStatus::Unsupported => CRIMSON,
        _ => TEXT_MUTED,
    };
    gfx.draw_text(
        label,
        RectF::xywh(x, y, w - 84.0, 16.0),
        FontKind::Tiny,
        TEXT_SECONDARY,
        TextAlign::Left,
    );
    gfx.draw_text(
        status.label(),
        RectF::xywh(x + w - 82.0, y, 82.0, 16.0),
        FontKind::Tiny,
        col,
        TextAlign::Right,
    );
}

fn min_max<F>(pts: &[TelemetryPoint], f: F) -> (String, String)
where
    F: Fn(&TelemetryPoint) -> Option<f32>,
{
    let mut mn = f32::INFINITY;
    let mut mx = f32::NEG_INFINITY;
    for p in pts {
        if let Some(v) = f(p) {
            if v < mn {
                mn = v;
            }
            if v > mx {
                mx = v;
            }
        }
    }
    if mn.is_finite() && mx.is_finite() {
        (format!("{mn:.0}°"), format!("{mx:.0}°"))
    } else {
        ("--°".into(), "--°".into())
    }
}

#[allow(dead_code)]
fn _keep_validity(_: SensorValidity) {}
