#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gfx;
mod ipc_worker;
mod platform;
mod state;
mod views;

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use rustsense_core::{
    AccentTheme, AppSettings, FanMode, PerformanceMode, ProfilePayload, SamplingMode,
    TemperatureUnit,
};
use rustsense_fan::default_curves;
use tracing_subscriber::EnvFilter;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, VK_1, VK_2, VK_3, VK_4, VK_5, VK_F9, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect,
    GetMessageW, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassW, SendMessageW, SetTimer,
    SetWindowPos, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, ICON_BIG, ICON_SMALL,
    IDC_ARROW, MINMAXINFO, MSG, SWP_NOMOVE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW,
    WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_GETMINMAXINFO, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP,
    WM_SETICON, WM_SIZE, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

use crate::gfx::GfxContext;
use crate::ipc_worker::{IpcWorker, ServiceCommand};
use crate::platform::{
    acquire_single_instance, add_tray_icon, check_latest_release, enable_dark_titlebar,
    enable_per_monitor_dpi, load_app_icon, notify_hwnd, remove_tray_icon, set_launch_at_startup,
    show_tray_menu, volume_space_gb, window_dpi_scale, TRAY_CMD_AUTO_FAN, TRAY_CMD_EXIT,
    TRAY_CMD_PROFILE_GAMING, TRAY_CMD_PROFILE_QUIET, TRAY_CMD_SHOW, WM_APP_STATE_UPDATED,
    WM_APP_TRAYICON,
};

const SPLASH_TIMER_ID: usize = 77;
use crate::state::{
    AppState, CurveEditState, DragTarget, ScenarioSubTab, Tab, UiAction, COMPACT_HEIGHT,
    COMPACT_WIDTH, DEFAULT_HEIGHT, DEFAULT_WIDTH, MIN_HEIGHT, MIN_WIDTH, TOP_BAR_HEIGHT,
};

struct WindowRuntime {
    gfx: GfxContext,
    state: Arc<Mutex<AppState>>,
    worker: IpcWorker,
    dpi_scale: f32,
    quitting: bool,
}

thread_local! {
    static RUNTIME: RefCell<Option<WindowRuntime>> = const { RefCell::new(None) };
}

fn main() {
    let settings = AppSettings::load();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new(settings.log_level.as_str())),
        )
        .init();

    let mock_requested = std::env::args().any(|a| a == "--mock");
    let use_mock = cfg!(debug_assertions) && mock_requested;
    if mock_requested && !cfg!(debug_assertions) {
        tracing::warn!("Ignoring --mock flag in production release build");
    }
    let start_minimized = settings.start_minimized || std::env::args().any(|a| a == "--minimized");

    enable_per_monitor_dpi();

    // Prevent duplicate UI instances (focuses existing window if already running).
    let Some(_instance_guard) = acquire_single_instance() else {
        return;
    };

    let gfx = match GfxContext::new() {
        Ok(g) => g,
        Err(e) => {
            tracing::error!("Direct2D/DirectWrite initialization failed: {e}");
            return;
        }
    };

    let init_sampling = settings.sampling_interval_ms.clamp(500, 10_000);
    let compact = settings.compact_mode;
    let auto_svc = settings.auto_start_service;
    let show_splash = settings.startup_splash_enabled && !start_minimized && !compact;
    let splash_ms = settings.startup_splash_ms.clamp(300, 3000);
    let state = Arc::new(Mutex::new(AppState::new(settings, use_mock, show_splash)));
    let worker = IpcWorker::spawn(Arc::clone(&state), use_mock, auto_svc, init_sampling);

    let class_name: PCWSTR = w!("RustSenseMainWindow");
    let (init_w, init_h) = if compact {
        (COMPACT_WIDTH, COMPACT_HEIGHT)
    } else {
        (DEFAULT_WIDTH, DEFAULT_HEIGHT)
    };

    // SAFETY: Standard Win32 window class registration, creation, and message loop.
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let big_icon = load_app_icon(48);
        let small_icon = load_app_icon(16);
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            hIcon: big_icon.unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let mut wr = RECT {
            left: 0,
            top: 0,
            right: init_w,
            bottom: init_h,
        };
        let _ = AdjustWindowRectEx(&mut wr, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0));

        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("RustSense"),
            WS_OVERLAPPEDWINDOW,
            120,
            80,
            wr.right - wr.left,
            wr.bottom - wr.top,
            None,
            None,
            hinst,
            None,
        ) else {
            tracing::error!("CreateWindowExW failed");
            return;
        };

        if let Some(icon) = big_icon {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(icon.0 as isize),
            );
        }
        if let Some(icon) = small_icon {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_SMALL as usize),
                LPARAM(icon.0 as isize),
            );
        }
        enable_dark_titlebar(hwnd);
        let scale = window_dpi_scale(hwnd);
        let mut wr_dpi = RECT {
            left: 0,
            top: 0,
            right: (init_w as f32 * scale) as i32,
            bottom: (init_h as f32 * scale) as i32,
        };
        let _ = AdjustWindowRectEx(&mut wr_dpi, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0));
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            wr_dpi.right - wr_dpi.left,
            wr_dpi.bottom - wr_dpi.top,
            SWP_NOMOVE | SWP_NOZORDER,
        );

        worker.bind_hwnd(hwnd.0 as isize);
        add_tray_icon(hwnd, "RustSense — Hardware Control");

        RUNTIME.with(|slot| {
            *slot.borrow_mut() = Some(WindowRuntime {
                gfx,
                state,
                worker,
                dpi_scale: scale,
                quitting: false,
            });
        });

        if !start_minimized {
            let _ = ShowWindow(hwnd, SW_SHOW);
            if show_splash {
                let _ = SetTimer(hwnd, SPLASH_TIMER_ID, splash_ms, None);
            }
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        remove_tray_icon(hwnd);
    }

    RUNTIME.with(|slot| {
        if let Some(mut rt) = slot.borrow_mut().take() {
            rt.worker.shutdown();
        }
    });
}

fn invalidate_content_only(hwnd: HWND, scale: f32, compact: bool) {
    // SAFETY: Valid live window handle; skips redrawing the static top nav bar on telemetry ticks.
    unsafe {
        if compact {
            let _ = InvalidateRect(hwnd, None, false);
            return;
        }
        let mut cr = RECT::default();
        let _ = GetClientRect(hwnd, &mut cr);
        let dirty = RECT {
            left: 0,
            top: (TOP_BAR_HEIGHT * scale) as i32,
            right: cr.right,
            bottom: cr.bottom,
        };
        let _ = InvalidateRect(hwnd, Some(&dirty), false);
    }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            RUNTIME.with(|slot| {
                let mut opt = slot.borrow_mut();
                let Some(rt) = opt.as_mut() else {
                    return;
                };
                unsafe {
                    let mut ps = PAINTSTRUCT::default();
                    let _ = BeginPaint(hwnd, &mut ps);
                    let mut cr = RECT::default();
                    let _ = GetClientRect(hwnd, &mut cr);
                    let w_px = (cr.right - cr.left).max(1) as u32;
                    let h_px = (cr.bottom - cr.top).max(1) as u32;
                    let dpi = rt.dpi_scale * 96.0;
                    if rt.gfx.ensure_target(hwnd, w_px, h_px, dpi).is_ok() && rt.gfx.begin_draw() {
                        let log_w = w_px as f32 / rt.dpi_scale;
                        let log_h = h_px as f32 / rt.dpi_scale;
                        if let Ok(mut st) = rt.state.lock() {
                            views::render(&mut rt.gfx, &mut st, log_w, log_h);
                        }
                        if !rt.gfx.end_draw() {
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                    }
                    let _ = EndPaint(hwnd, &ps);
                }
            });
            LRESULT(0)
        }
        WM_SIZE => {
            let w_px = (lparam.0 & 0xFFFF) as u32;
            let h_px = ((lparam.0 >> 16) & 0xFFFF) as u32;
            RUNTIME.with(|slot| {
                if let Some(rt) = slot.borrow_mut().as_mut() {
                    rt.gfx.resize(w_px, h_px);
                    rt.worker.set_paused(wparam.0 == 1);
                }
            });
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as f32;
            let scale = (new_dpi / 96.0).max(0.5);
            let suggested = unsafe { *(lparam.0 as *const RECT) };
            RUNTIME.with(|slot| {
                if let Some(rt) = slot.borrow_mut().as_mut() {
                    rt.dpi_scale = scale;
                    rt.gfx.set_dpi(new_dpi);
                }
            });
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER,
                );
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            unsafe {
                let info = &mut *(lparam.0 as *mut MINMAXINFO);
                let (min_w, min_h, scale) = RUNTIME.with(|slot| {
                    let b = slot.borrow();
                    if let Some(rt) = b.as_ref() {
                        let compact = rt
                            .state
                            .lock()
                            .map(|s| s.settings.compact_mode)
                            .unwrap_or(false);
                        if compact {
                            (COMPACT_WIDTH, COMPACT_HEIGHT, rt.dpi_scale)
                        } else {
                            (MIN_WIDTH, MIN_HEIGHT, rt.dpi_scale)
                        }
                    } else {
                        (MIN_WIDTH, MIN_HEIGHT, 1.0)
                    }
                });
                info.ptMinTrackSize.x = (min_w as f32 * scale) as i32;
                info.ptMinTrackSize.y = (min_h as f32 * scale) as i32;
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == SPLASH_TIMER_ID {
                unsafe {
                    let _ = KillTimer(hwnd, SPLASH_TIMER_ID);
                }
                RUNTIME.with(|slot| {
                    if let Some(rt) = slot.borrow().as_ref() {
                        if let Ok(mut st) = rt.state.lock() {
                            st.splash_active = false;
                        }
                    }
                });
                unsafe {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_APP_STATE_UPDATED => {
            // Partial invalidation: skip redraw while splash is active or on static Settings with sidebar collapsed
            RUNTIME.with(|slot| {
                if let Some(rt) = slot.borrow().as_ref() {
                    let (should_draw, compact) = rt
                        .state
                        .lock()
                        .map(|s| {
                            if s.splash_active {
                                return (false, false);
                            }
                            let dynamic_tab = matches!(
                                s.active_tab,
                                Tab::Home | Tab::Scenario | Tab::Monitoring | Tab::Checkup
                            ) || !s.sidebar_collapsed
                                || s.settings.compact_mode;
                            (dynamic_tab || !s.service_connected, s.settings.compact_mode)
                        })
                        .unwrap_or((true, false));
                    if should_draw {
                        invalidate_content_only(hwnd, rt.dpi_scale, compact);
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_TRAYICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONDBLCLK || ev == WM_LBUTTONDOWN {
                RUNTIME.with(|slot| {
                    if let Some(rt) = slot.borrow().as_ref() {
                        rt.worker.set_paused(false);
                    }
                });
                unsafe {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = InvalidateRect(hwnd, None, false);
                }
            } else if ev == WM_RBUTTONUP {
                let cmd = show_tray_menu(hwnd);
                match cmd {
                    TRAY_CMD_SHOW => {
                        RUNTIME.with(|slot| {
                            if let Some(rt) = slot.borrow().as_ref() {
                                rt.worker.set_paused(false);
                            }
                        });
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                            let _ = ShowWindow(hwnd, SW_SHOW);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                    }
                    TRAY_CMD_AUTO_FAN => {
                        RUNTIME.with(|slot| {
                            if let Some(rt) = slot.borrow().as_ref() {
                                rt.worker.send(ServiceCommand::ClearFanCurve);
                            }
                        });
                    }
                    TRAY_CMD_PROFILE_GAMING => {
                        RUNTIME.with(|slot| {
                            if let Some(rt) = slot.borrow().as_ref() {
                                rt.worker
                                    .send(ServiceCommand::ApplyProfile("Gaming".into()));
                            }
                        });
                    }
                    TRAY_CMD_PROFILE_QUIET => {
                        RUNTIME.with(|slot| {
                            if let Some(rt) = slot.borrow().as_ref() {
                                rt.worker
                                    .send(ServiceCommand::ApplyProfile("Quiet Occasion".into()));
                            }
                        });
                    }
                    TRAY_CMD_EXIT => {
                        RUNTIME.with(|slot| {
                            if let Some(rt) = slot.borrow_mut().as_mut() {
                                rt.quitting = true;
                            }
                        });
                        unsafe {
                            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x_px, y_px) = mouse_xy(lparam);
            let mut need_repaint = false;
            RUNTIME.with(|slot| {
                if let Some(rt) = slot.borrow_mut().as_mut() {
                    let x = x_px / rt.dpi_scale;
                    let y = y_px / rt.dpi_scale;
                    if let Ok(mut st) = rt.state.lock() {
                        if let Some(drag) = st.active_drag.clone() {
                            apply_drag(&mut st, &drag, x, y);
                            need_repaint = true;
                        } else {
                            let prev_hover = st.hover_point;
                            st.hover_point = Some((x, y));
                            let in_chart =
                                st.monitoring_chart_bounds.is_some_and(|b| b.contains(x, y));
                            let hit_before = prev_hover.is_some_and(|(px, py)| {
                                st.hitboxes.iter().any(|h| h.rect.contains(px, py))
                            });
                            let hit_now = st.hitboxes.iter().any(|h| h.rect.contains(x, y));
                            if in_chart || hit_before != hit_now {
                                need_repaint = true;
                            }
                        }
                    }
                }
            });
            if need_repaint {
                unsafe {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x_px, y_px) = mouse_xy(lparam);
            let mut start_drag = false;
            RUNTIME.with(|slot| {
                if let Some(rt) = slot.borrow_mut().as_mut() {
                    let x = x_px / rt.dpi_scale;
                    let y = y_px / rt.dpi_scale;
                    let hit = rt.state.lock().ok().and_then(|st| {
                        st.hitboxes
                            .iter()
                            .rev()
                            .find(|h| h.rect.contains(x, y))
                            .cloned()
                    });
                    if let Some(hb) = hit {
                        match hb.action {
                            UiAction::DragCpuSlider => {
                                if let Ok(mut st) = rt.state.lock() {
                                    st.active_drag = Some(DragTarget::CpuSlider(hb.rect));
                                    apply_drag(&mut st, &DragTarget::CpuSlider(hb.rect), x, y);
                                }
                                start_drag = true;
                            }
                            UiAction::DragGpuSlider => {
                                if let Ok(mut st) = rt.state.lock() {
                                    st.active_drag = Some(DragTarget::GpuSlider(hb.rect));
                                    apply_drag(&mut st, &DragTarget::GpuSlider(hb.rect), x, y);
                                }
                                start_drag = true;
                            }
                            UiAction::DragCurvePoint(idx) => {
                                if let Ok(mut st) = rt.state.lock() {
                                    if let Some(plot) = st.fan_curve_plot_bounds {
                                        st.active_drag = Some(DragTarget::CurvePoint {
                                            index: idx,
                                            plot_rect: plot,
                                        });
                                        start_drag = true;
                                    }
                                }
                            }
                            other => handle_action(hwnd, rt, other),
                        }
                        unsafe {
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                    }
                }
            });
            if start_drag {
                unsafe {
                    let _ = SetCapture(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            RUNTIME.with(|slot| {
                if let Some(rt) = slot.borrow_mut().as_mut() {
                    if let Ok(mut st) = rt.state.lock() {
                        st.active_drag = None;
                    }
                }
            });
            unsafe {
                let _ = ReleaseCapture();
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            RUNTIME.with(|slot| {
                if let Some(rt) = slot.borrow_mut().as_mut() {
                    let next_tab = if vk == VK_1.0 {
                        Some(Tab::Home)
                    } else if vk == VK_2.0 {
                        Some(Tab::Scenario)
                    } else if vk == VK_3.0 {
                        Some(Tab::Settings)
                    } else if vk == VK_4.0 {
                        Some(Tab::Checkup)
                    } else if vk == VK_5.0 {
                        Some(Tab::Monitoring)
                    } else if vk == VK_F9.0 {
                        if let Ok(mut st) = rt.state.lock() {
                            st.sidebar_collapsed = !st.sidebar_collapsed;
                        }
                        unsafe {
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        None
                    } else if vk == VK_TAB.0 {
                        rt.state
                            .lock()
                            .ok()
                            .map(|s| Tab::from_index(s.active_tab.index() + 1))
                    } else {
                        None
                    };
                    if let Some(t) = next_tab {
                        switch_tab(rt, t);
                        unsafe {
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_CLOSE => {
            let hide_to_tray = RUNTIME.with(|slot| {
                let b = slot.borrow();
                let Some(rt) = b.as_ref() else {
                    return false;
                };
                if rt.quitting {
                    return false;
                }
                rt.state
                    .lock()
                    .map(|s| s.settings.minimize_to_tray)
                    .unwrap_or(false)
            });
            if hide_to_tray {
                RUNTIME.with(|slot| {
                    if let Some(rt) = slot.borrow().as_ref() {
                        rt.worker.set_paused(true);
                    }
                });
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                return LRESULT(0);
            }
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn switch_tab(rt: &WindowRuntime, tab: Tab) {
    if let Ok(mut st) = rt.state.lock() {
        st.active_tab = tab;
        if st.settings.restore_monitoring_state {
            st.settings.last_active_tab = tab.index() as u8;
            let _ = st.settings.save();
        }
    }
    let mode = match tab {
        Tab::Monitoring | Tab::Scenario | Tab::Home => SamplingMode::Normal,
        Tab::Settings | Tab::Checkup => SamplingMode::Background,
    };
    rt.worker.send(ServiceCommand::SetSamplingMode(mode));
}

fn mouse_xy(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    (x, y)
}

fn apply_drag(st: &mut AppState, drag: &DragTarget, x: f32, y: f32) {
    match drag {
        DragTarget::CpuSlider(rect) => {
            let frac = ((x - rect.left) / rect.width().max(1.0)).clamp(0.0, 1.0);
            st.cpu_slider_pct = (30.0 + frac * 70.0).round() as u8;
        }
        DragTarget::GpuSlider(rect) => {
            let frac = ((x - rect.left) / rect.width().max(1.0)).clamp(0.0, 1.0);
            st.gpu_slider_pct = (30.0 + frac * 70.0).round() as u8;
        }
        DragTarget::CurvePoint { index, plot_rect } => {
            if let Some(pt) = st.active_curve.points.get_mut(*index) {
                let fx = ((x - plot_rect.left) / plot_rect.width().max(1.0)).clamp(0.0, 1.0);
                let fy = ((plot_rect.bottom - y) / plot_rect.height().max(1.0)).clamp(0.3, 1.0);
                pt.temp_c = (30.0 + fx * 70.0).round();
                pt.speed_pct = (fy * 100.0).round().clamp(30.0, 100.0) as u8;
            }
            st.enforce_curve_monotonic(*index);
        }
    }
}

fn handle_action(hwnd: HWND, rt: &mut WindowRuntime, action: UiAction) {
    match action {
        UiAction::SelectTab(tab) => switch_tab(rt, tab),
        UiAction::SelectScenarioSubTab(sub) => {
            if let Ok(mut st) = rt.state.lock() {
                st.active_tab = Tab::Scenario;
                st.scenario_subtab = sub;
            }
            let mode = match sub {
                ScenarioSubTab::FanControl => SamplingMode::Normal,
                _ => SamplingMode::Normal,
            };
            rt.worker.send(ServiceCommand::SetSamplingMode(mode));
        }
        UiAction::SelectSettingsCategory(cat) => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings_cat = cat;
            }
        }
        UiAction::ToggleSidebar => {
            if let Ok(mut st) = rt.state.lock() {
                st.sidebar_collapsed = !st.sidebar_collapsed;
            }
        }
        UiAction::ToggleHomeDial => {
            if let Ok(mut st) = rt.state.lock() {
                st.home_dial_is_gpu = !st.home_dial_is_gpu;
            }
        }
        UiAction::CycleActiveProfile => {
            let next_name = rt.state.lock().ok().and_then(|st| {
                if st.profiles.is_empty() {
                    return None;
                }
                let idx = st
                    .profiles
                    .iter()
                    .position(|p| p.name == st.active_profile)
                    .unwrap_or(0);
                Some(st.profiles[(idx + 1) % st.profiles.len()].name.clone())
            });
            if let Some(name) = next_name {
                rt.worker.send(ServiceCommand::ApplyProfile(name));
            }
        }
        UiAction::ToggleCompact => {
            let (compact, scale) = if let Ok(mut st) = rt.state.lock() {
                st.settings.compact_mode = !st.settings.compact_mode;
                let _ = st.settings.save();
                (st.settings.compact_mode, rt.dpi_scale)
            } else {
                return;
            };
            let (w, h) = if compact {
                (COMPACT_WIDTH, COMPACT_HEIGHT)
            } else {
                (DEFAULT_WIDTH, DEFAULT_HEIGHT)
            };
            let mut wr = RECT {
                left: 0,
                top: 0,
                right: (w as f32 * scale) as i32,
                bottom: (h as f32 * scale) as i32,
            };
            unsafe {
                let _ = AdjustWindowRectEx(&mut wr, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0));
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    wr.right - wr.left,
                    wr.bottom - wr.top,
                    SWP_NOMOVE | SWP_NOZORDER,
                );
            }
        }
        UiAction::ApplyProfile(name) => rt.worker.send(ServiceCommand::ApplyProfile(name)),
        UiAction::CreateCustomProfile => {
            if let Ok(mut st) = rt.state.lock() {
                let name = format!("Custom {}", st.next_custom_idx);
                st.next_custom_idx += 1;
                let p = ProfilePayload {
                    name,
                    description: "User custom profile".into(),
                    performance_mode: PerformanceMode::Balanced,
                    fan_mode: st.fan_state.mode,
                    cpu_fan_pct: st.cpu_slider_pct,
                    gpu_fan_pct: st.gpu_slider_pct,
                    audio_mode: st
                        .toggles
                        .sound_mode
                        .unwrap_or(rustsense_core::AudioMode::Automatic),
                    display_power_saver: st.toggles.display_power_saver.unwrap_or(true),
                    win_key_enabled: st.toggles.win_key_enabled.unwrap_or(true),
                    backlight_30s: st.toggles.backlight_30s.unwrap_or(false),
                };
                rt.worker.send(ServiceCommand::UpsertProfile(p));
            }
        }
        UiAction::DuplicateProfile(name) => {
            if let Ok(mut st) = rt.state.lock() {
                if let Some(src) = st.profiles.iter().find(|p| p.name == name).cloned() {
                    let new_name = format!("{} Copy {}", src.name, st.next_custom_idx);
                    st.next_custom_idx += 1;
                    let mut clone = src;
                    clone.name = new_name;
                    rt.worker.send(ServiceCommand::UpsertProfile(clone));
                }
            }
        }
        UiAction::RenameProfile(old_name) => {
            if let Ok(mut st) = rt.state.lock() {
                let new_name = format!("Profile {}", st.next_custom_idx);
                st.next_custom_idx += 1;
                rt.worker
                    .send(ServiceCommand::RenameProfile { old_name, new_name });
            }
        }
        UiAction::CycleProfilePerf(name) => {
            if let Ok(st) = rt.state.lock() {
                if let Some(mut p) = st.profiles.iter().find(|p| p.name == name).cloned() {
                    p.performance_mode = match p.performance_mode {
                        PerformanceMode::Quiet => PerformanceMode::Eco,
                        PerformanceMode::Eco => PerformanceMode::Balanced,
                        PerformanceMode::Balanced => PerformanceMode::Performance,
                        PerformanceMode::Performance => PerformanceMode::Turbo,
                        PerformanceMode::Turbo => PerformanceMode::Quiet,
                    };
                    rt.worker.send(ServiceCommand::UpsertProfile(p));
                }
            }
        }
        UiAction::CycleProfileFan(name) => {
            if let Ok(st) = rt.state.lock() {
                if let Some(mut p) = st.profiles.iter().find(|p| p.name == name).cloned() {
                    p.fan_mode = match p.fan_mode {
                        FanMode::Auto => FanMode::Max,
                        FanMode::Max => FanMode::Custom,
                        FanMode::Custom => FanMode::Auto,
                    };
                    rt.worker.send(ServiceCommand::UpsertProfile(p));
                }
            }
        }
        UiAction::DeleteProfile(name) => rt.worker.send(ServiceCommand::DeleteProfile(name)),
        UiAction::SetPerformanceMode(m) => rt.worker.send(ServiceCommand::SetPerformanceMode(m)),
        UiAction::SetPowerPlan(guid) => rt.worker.send(ServiceCommand::SetPowerPlan(guid)),
        UiAction::SetFanMode(m) => rt.worker.send(ServiceCommand::SetFanMode(m)),
        UiAction::RestoreAutoFans => rt.worker.send(ServiceCommand::ClearFanCurve),
        UiAction::ApplyCpuFan => {
            if let Ok(st) = rt.state.lock() {
                rt.worker.send(ServiceCommand::SetCustomFan {
                    fan_name: "CPU".into(),
                    auto: false,
                    speed_pct: st.cpu_slider_pct,
                });
            }
        }
        UiAction::ApplyGpuFan => {
            if let Ok(st) = rt.state.lock() {
                rt.worker.send(ServiceCommand::SetCustomFan {
                    fan_name: "GPU".into(),
                    auto: false,
                    speed_pct: st.gpu_slider_pct,
                });
            }
        }
        UiAction::SelectCurvePreset(idx) => {
            let presets = default_curves();
            if let Some(c) = presets.get(idx) {
                if let Ok(mut st) = rt.state.lock() {
                    st.curve_preset_idx = idx;
                    st.active_curve = c.clone();
                    st.curve_edit_state = CurveEditState::Pending;
                    st.status_message = format!("Loaded preset \"{}\" (pending apply)", c.name);
                }
            }
        }
        UiAction::AddCurvePoint => {
            if let Ok(mut st) = rt.state.lock() {
                st.add_curve_point();
                st.status_message = "Added control point (pending apply)".into();
            }
        }
        UiAction::RemoveCurvePoint => {
            if let Ok(mut st) = rt.state.lock() {
                st.remove_curve_point();
                st.status_message = "Removed control point (pending apply)".into();
            }
        }
        UiAction::ResetCurve => {
            if let Ok(mut st) = rt.state.lock() {
                st.active_curve = st.saved_curve.clone();
                st.curve_edit_state = CurveEditState::Saved;
                st.status_message = "Curve reset to last saved".into();
            }
        }
        UiAction::ApplyActiveCurve => {
            if let Ok(st) = rt.state.lock() {
                rt.worker
                    .send(ServiceCommand::SetFanCurve(st.active_curve.clone()));
            }
        }
        UiAction::ClearFanCurve => rt.worker.send(ServiceCommand::ClearFanCurve),
        UiAction::SelectTimeWindow(w) => {
            if let Ok(mut st) = rt.state.lock() {
                st.time_window = w;
            }
        }
        UiAction::TogglePauseHistory => {
            if let Ok(mut st) = rt.state.lock() {
                st.history_paused = !st.history_paused;
                st.status_message = if st.history_paused {
                    "History recording paused".into()
                } else {
                    "History recording resumed".into()
                };
            }
        }
        UiAction::ClearHistory => rt.worker.send(ServiceCommand::ClearHistory),
        UiAction::ExportCsv => {
            if let Ok(mut st) = rt.state.lock() {
                let path = std::env::temp_dir().join("rustsense_telemetry.csv");
                match std::fs::write(&path, st.export_history_csv()) {
                    Ok(()) => st.status_message = format!("Exported {}", path.display()),
                    Err(e) => st.error_message = Some(format!("CSV export failed: {e}")),
                }
            }
        }
        UiAction::ToggleBacklight30s => {
            let next = rt
                .state
                .lock()
                .ok()
                .and_then(|s| s.toggles.backlight_30s)
                .map(|v| !v)
                .unwrap_or(true);
            rt.worker.send(ServiceCommand::SetBacklight30s(next));
        }
        UiAction::ToggleStickyKey => {
            let next = rt
                .state
                .lock()
                .ok()
                .and_then(|s| s.toggles.sticky_key)
                .map(|v| !v)
                .unwrap_or(true);
            rt.worker.send(ServiceCommand::SetStickyKey(next));
        }
        UiAction::ToggleWinKey => {
            let next = rt
                .state
                .lock()
                .ok()
                .and_then(|s| s.toggles.win_key_enabled)
                .map(|v| !v)
                .unwrap_or(false);
            rt.worker.send(ServiceCommand::SetWinKey(next));
        }
        UiAction::ToggleDisplayPowerSaver => {
            let next = rt
                .state
                .lock()
                .ok()
                .and_then(|s| s.toggles.display_power_saver)
                .map(|v| !v)
                .unwrap_or(true);
            rt.worker.send(ServiceCommand::SetDisplayPowerSaver(next));
        }
        UiAction::SetSoundMode(m) => rt.worker.send(ServiceCommand::SetSoundMode(m)),
        UiAction::ToggleLaunchAtStartup => {
            if let Ok(mut st) = rt.state.lock() {
                let next = !st.startup_registered;
                match set_launch_at_startup(next, st.settings.start_minimized) {
                    Ok(()) => {
                        st.startup_registered = next;
                        st.settings.launch_at_startup = next;
                        let _ = st.settings.save();
                        st.status_message = format!(
                            "Start with Windows: {}",
                            if next { "Enabled" } else { "Disabled" }
                        );
                        st.error_message = None;
                    }
                    Err(e) => st.error_message = Some(e),
                }
            }
        }
        UiAction::ToggleMinimizeToTray => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.minimize_to_tray = !st.settings.minimize_to_tray;
                let _ = st.settings.save();
            }
        }
        UiAction::ToggleStartMinimized => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.start_minimized = !st.settings.start_minimized;
                if st.startup_registered {
                    let _ = set_launch_at_startup(true, st.settings.start_minimized);
                }
                let _ = st.settings.save();
            }
        }
        UiAction::ToggleAutoStartService => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.auto_start_service = !st.settings.auto_start_service;
                let _ = st.settings.save();
                st.status_message = format!(
                    "Auto-start service: {}",
                    if st.settings.auto_start_service {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
        }
        UiAction::ToggleStartupSplash => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.startup_splash_enabled = !st.settings.startup_splash_enabled;
                let _ = st.settings.save();
            }
        }
        UiAction::CycleSplashDuration => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.startup_splash_ms = match st.settings.startup_splash_ms {
                    0..=600 => 900,
                    601..=1100 => 1500,
                    1101..=1700 => 2000,
                    _ => 500,
                };
                let _ = st.settings.save();
                st.status_message = format!(
                    "Startup splash duration: {} ms",
                    st.settings.startup_splash_ms
                );
            }
        }
        UiAction::ToggleRestoreView => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.restore_monitoring_state = !st.settings.restore_monitoring_state;
                let _ = st.settings.save();
            }
        }
        UiAction::ToggleTempUnit => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.temperature_unit = match st.settings.temperature_unit {
                    TemperatureUnit::Celsius => TemperatureUnit::Fahrenheit,
                    TemperatureUnit::Fahrenheit => TemperatureUnit::Celsius,
                };
                let _ = st.settings.save();
            }
        }
        UiAction::CycleSamplingInterval => {
            if let Ok(mut st) = rt.state.lock() {
                let next = match st.settings.sampling_interval_ms {
                    0..=700 => 1000,
                    701..=1500 => 2000,
                    1501..=3000 => 5000,
                    _ => 500,
                };
                st.settings.sampling_interval_ms = next;
                let _ = st.settings.save();
                rt.worker
                    .sampling_ms
                    .store(next, std::sync::atomic::Ordering::Relaxed);
                rt.worker.send(ServiceCommand::SetSamplingIntervalMs(next));
                st.status_message = format!("Sampling interval set to {next} ms");
            }
        }
        UiAction::SetAccentTheme(theme) => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.accent_theme = if AccentTheme::ALL.contains(&theme) {
                    theme
                } else {
                    AccentTheme::Crimson
                };
                let _ = st.settings.save();
            }
        }
        UiAction::CycleLogLevel => {
            if let Ok(mut st) = rt.state.lock() {
                st.settings.log_level = match st.settings.log_level.as_str() {
                    "error" => "warn".into(),
                    "warn" => "info".into(),
                    "info" => "debug".into(),
                    _ => "error".into(),
                };
                let _ = st.settings.save();
                st.status_message = format!(
                    "Log level saved ({}) — applies on restart",
                    st.settings.log_level
                );
            }
        }
        UiAction::RunCheckup => {
            if let Ok(mut st) = rt.state.lock() {
                let ts = st.stamp_now();
                st.last_check_battery = Some(ts.clone());
                st.last_check_storage = Some(ts.clone());
                st.last_check_ram = Some(ts);
                st.system_drive_space = volume_space_gb("C:\\");
            }
            rt.worker.send(ServiceCommand::RunCheckup);
        }
        UiAction::CheckComponent(comp) => {
            if let Ok(mut st) = rt.state.lock() {
                let ts = st.stamp_now();
                match comp {
                    "battery" => st.last_check_battery = Some(ts),
                    "storage" => {
                        st.system_drive_space = volume_space_gb("C:\\");
                        st.last_check_storage = Some(ts);
                    }
                    "ram" => st.last_check_ram = Some(ts),
                    _ => {}
                }
                st.status_message = format!("Checked {comp} status");
            }
            rt.worker.send(ServiceCommand::RunCheckup);
        }
        UiAction::CheckUpdate => {
            if let Ok(mut st) = rt.state.lock() {
                st.update_status = "Checking releases...".into();
                st.status_message = "Checking GitHub for RustSense updates...".into();
            }
            let st_arc = Arc::clone(&rt.state);
            let hwnd_raw = hwnd.0 as isize;
            let _ = std::thread::Builder::new()
                .name("rustsense-update".into())
                .spawn(move || {
                    let result = check_latest_release(env!("CARGO_PKG_VERSION"));
                    if let Ok(mut st) = st_arc.lock() {
                        st.status_message = result.clone();
                        st.update_status = result;
                    }
                    notify_hwnd(hwnd_raw);
                });
        }
        UiAction::RefreshMetadata => rt.worker.send(ServiceCommand::RefreshMetadata),
        UiAction::ReconnectService => rt.worker.send(ServiceCommand::ReconnectNow),
        UiAction::DragCpuSlider | UiAction::DragGpuSlider | UiAction::DragCurvePoint(_) => {}
    }
}
