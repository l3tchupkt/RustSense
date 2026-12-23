//! Isolated unsafe Win32 platform helpers (DPI, dark title bar, tray icon, startup registry).

use windows::core::{PCWSTR, w};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW, SetForegroundWindow,
    TrackPopupMenu, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, WM_APP,
};

pub const WM_APP_STATE_UPDATED: u32 = WM_APP + 10;
pub const WM_APP_TRAYICON: u32 = WM_APP + 11;

pub const TRAY_CMD_SHOW: usize = 1001;
pub const TRAY_CMD_AUTO_FAN: usize = 1002;
pub const TRAY_CMD_PROFILE_GAMING: usize = 1003;
pub const TRAY_CMD_PROFILE_QUIET: usize = 1004;
pub const TRAY_CMD_EXIT: usize = 1005;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: PCWSTR = w!("RustSense");

/// Enables Per-Monitor V2 DPI awareness before any window is created.
pub fn enable_per_monitor_dpi() {
    // SAFETY: Standard startup Win32 call; fails harmlessly if already set by manifest.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn window_dpi_scale(hwnd: HWND) -> f32 {
    // SAFETY: Valid window handle; falls back to 96 DPI if 0.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / 96.0
    }
}

/// Requests the native Windows 10/11 dark title bar frame.
pub fn enable_dark_titlebar(hwnd: HWND) {
    let enabled = BOOL(1);
    // SAFETY: Passing valid stack-allocated BOOL with exact byte size.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &enabled as *const BOOL as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );
    }
}

/// Installs the system tray icon bound to `hwnd`.
pub fn add_tray_icon(hwnd: HWND, tooltip: &str) {
    let mut tip = [0u16; 128];
    for (i, u) in tooltip.encode_utf16().take(127).enumerate() {
        tip[i] = u;
    }
    // SAFETY: Loading stock application icon and registering notify icon for valid hwnd.
    unsafe {
        let icon = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        let data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_APP_TRAYICON,
            hIcon: icon,
            szTip: tip,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
    }
}

/// Removes the system tray icon on exit.
pub fn remove_tray_icon(hwnd: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    // SAFETY: Removing notify icon registered by `add_tray_icon`.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

/// Shows the native tray context menu and returns the selected command ID.
pub fn show_tray_menu(hwnd: HWND) -> usize {
    // SAFETY: Standard Win32 popup menu lifecycle with explicit DestroyMenu cleanup.
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return 0;
        };
        let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_SHOW, w!("Open RustSense"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_AUTO_FAN, w!("Restore Fans to Auto"));
        let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_PROFILE_GAMING, w!("Profile: Gaming"));
        let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_PROFILE_QUIET, w!("Profile: Quiet Occasion"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_EXIT, w!("Exit RustSense"));

        let mut pt = windows::Win32::Foundation::POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        cmd.0 as usize
    }
}

/// Adds or removes RustSense from `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn set_launch_at_startup(enabled: bool) -> Result<(), String> {
    // SAFETY: Scoped HKCU registry write with explicit RegCloseKey cleanup.
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_SET_VALUE, &mut hkey);
        if status.is_err() {
            return Err(format!("RegOpenKeyExW failed: {:?}", status));
        }
        let result = if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned();
            let quoted = format!("\"{exe}\"");
            let utf16: Vec<u16> = quoted.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * 2);
            RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(bytes))
        } else {
            RegDeleteValueW(hkey, RUN_VALUE_NAME)
        };
        let _ = RegCloseKey(hkey);
        if result.is_err() && enabled {
            return Err(format!("RegSetValueExW failed: {:?}", result));
        }
        Ok(())
    }
}

pub fn notify_hwnd(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    // SAFETY: Posting custom WM_APP message to our own live window handle.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            hwnd,
            WM_APP_STATE_UPDATED,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

