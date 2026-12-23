//! Isolated unsafe Win32 platform helpers (DPI, dark title bar, tray icon, startup registry).

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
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

/// Loads the embedded official RustSense icon resource (ID 1) at the requested size.
pub fn load_app_icon(size_px: i32) -> Option<windows::Win32::UI::WindowsAndMessaging::HICON> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{LoadImageW, HICON, IMAGE_ICON, LR_DEFAULTCOLOR};
    // SAFETY: Loading icon resource ID 1 embedded by build.rs/rustsense.rc from our own module.
    unsafe {
        let hinst = GetModuleHandleW(None).ok()?;
        #[allow(clippy::manual_dangling_ptr)]
        let icon_id = PCWSTR(1usize as *const u16);
        let handle = LoadImageW(
            hinst,
            icon_id,
            IMAGE_ICON,
            size_px,
            size_px,
            LR_DEFAULTCOLOR,
        )
        .ok()?;
        if handle.0.is_null() {
            None
        } else {
            Some(HICON(handle.0))
        }
    }
}

/// Installs the system tray icon bound to `hwnd` using the official RustSense icon.
pub fn add_tray_icon(hwnd: HWND, tooltip: &str) {
    let mut tip = [0u16; 128];
    for (i, u) in tooltip.encode_utf16().take(127).enumerate() {
        tip[i] = u;
    }
    // SAFETY: Loading our embedded icon resource (fallback to stock app icon) for valid hwnd.
    unsafe {
        let icon = load_app_icon(32)
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default();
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
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            TRAY_CMD_AUTO_FAN,
            w!("Restore Fans to Auto"),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            TRAY_CMD_PROFILE_GAMING,
            w!("Profile: Gaming"),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            TRAY_CMD_PROFILE_QUIET,
            w!("Profile: Quiet Occasion"),
        );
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

/// Acquires a per-user named mutex to prevent duplicate RustSense UI instances.
/// Returns `Some(handle)` if this is the primary instance, or `None` if already running.
pub fn acquire_single_instance() -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    // SAFETY: Creating a named local mutex scoped to the current user session.
    unsafe {
        let handle = CreateMutexW(None, true, w!("Local\\RustSense_SingleInstance_v1")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = windows::Win32::Foundation::CloseHandle(handle);
            // Bring existing window forward if present.
            if let Ok(existing) = windows::Win32::UI::WindowsAndMessaging::FindWindowW(
                w!("RustSenseMainWindow"),
                None,
            ) {
                if !existing.0.is_null() {
                    let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                        existing,
                        windows::Win32::UI::WindowsAndMessaging::SW_RESTORE,
                    );
                    let _ = SetForegroundWindow(existing);
                }
            }
            return None;
        }
        Some(handle)
    }
}

/// Queries whether the per-user Windows Run registry entry is currently registered.
pub fn is_launch_at_startup_enabled() -> bool {
    // SAFETY: Read-only HKCU registry query with explicit RegCloseKey cleanup.
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let mut size: u32 = 0;
        let status = RegQueryValueExW(hkey, RUN_VALUE_NAME, None, None, None, Some(&mut size));
        let _ = RegCloseKey(hkey);
        status.is_ok() && size > 0
    }
}

/// Adds or removes RustSense from `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
/// Passes `--minimized` when `start_minimized` is enabled.
pub fn set_launch_at_startup(enabled: bool, start_minimized: bool) -> Result<(), String> {
    // SAFETY: Scoped HKCU registry write with explicit RegCloseKey cleanup.
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_SET_VALUE, &mut hkey);
        if status.is_err() {
            return Err(format!("Could not open startup registry key ({status:?})"));
        }
        let result = if enabled {
            let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
            if !exe_path.exists() {
                let _ = RegCloseKey(hkey);
                return Err("Application executable path not found".into());
            }
            let exe = exe_path.to_string_lossy();
            let val = if start_minimized {
                format!("\"{exe}\" --minimized")
            } else {
                format!("\"{exe}\"")
            };
            let utf16: Vec<u16> = val.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * 2);
            RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(bytes))
        } else {
            RegDeleteValueW(hkey, RUN_VALUE_NAME)
        };
        let _ = RegCloseKey(hkey);
        if result.is_err() && enabled {
            return Err(format!("Failed to update startup entry ({result:?})"));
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

/// Real free/total capacity for a Windows volume (e.g. `"C:\\"`) via `GetDiskFreeSpaceExW`.
pub fn volume_space_gb(root: &str) -> Option<(f64, f64)> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
    let mut free_avail = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    // SAFETY: Valid null-terminated UTF-16 volume path and stack u64 outputs.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&mut free_avail),
            Some(&mut total),
            Some(&mut total_free),
        )
    };
    if ok.is_err() || total == 0 {
        return None;
    }
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    Some((free_avail as f64 / GB, total as f64 / GB))
}

/// Checks GitHub Releases API for the latest published version of RustSense.
/// Never fabricates results when offline or when no release is published yet.
pub fn check_latest_release(current_version: &str) -> String {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("curl.exe")
        .args([
            "-sS",
            "-w",
            "\n%{http_code}",
            "--max-time",
            "5",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: RustSense",
            "https://api.github.com/repos/l3tchupkt/rustsense/releases/latest",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else {
        return "Update check unavailable".into();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines: Vec<&str> = text.lines().collect();
    let code = lines.pop().unwrap_or("").trim();
    if code == "404" {
        return format!("Up to date (v{current_version})");
    }
    if code != "200" {
        return "Unable to reach release server".into();
    }
    let body = lines.join("\n");
    let tag = body
        .split("\"tag_name\"")
        .nth(1)
        .and_then(|s| s.split('"').nth(1))
        .map(|s| s.trim().trim_start_matches('v').to_string());
    match tag {
        Some(latest) if latest == current_version => format!("Up to date (v{current_version})"),
        Some(latest) => format!("Update available: v{latest}"),
        None => format!("Current: v{current_version}"),
    }
}
