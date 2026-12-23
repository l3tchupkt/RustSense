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

/// Loads the embedded official RustSense icon resource (ID 1) at the requested size.
pub fn load_app_icon(size_px: i32) -> Option<windows::Win32::UI::WindowsAndMessaging::HICON> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{LoadImageW, HICON, IMAGE_ICON, LR_DEFAULTCOLOR};
    // SAFETY: Loading icon resource ID 1 embedded by build.rs/rustsense.rc from our own module.
    unsafe {
        let hinst = GetModuleHandleW(None).ok()?;
        let handle = LoadImageW(
            hinst,
            PCWSTR(1usize as *const u16),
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

#[derive(Debug, Clone)]
pub struct LocalAppShortcut {
    pub label: String,
    pub short_tag: String,
    pub description: String,
    pub target: String,
    pub args: String,
}

/// Discovers ONLY genuinely installed local hardware/system utilities.
pub fn detect_installed_apps() -> Vec<LocalAppShortcut> {
    let mut apps = Vec::new();
    let check_exe = |path: &str| std::path::Path::new(path).exists();

    let nv_app = r"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe";
    let nv_gfe = r"C:\Program Files\NVIDIA Corporation\NVIDIA GeForce Experience\NVIDIA GeForce Experience.exe";
    let nv_cp = r"C:\Windows\System32\nvcplui.exe";
    if check_exe(nv_app) {
        apps.push(LocalAppShortcut {
            label: "NVIDIA App".into(),
            short_tag: "NV".into(),
            description: "Installed GPU driver & performance utility".into(),
            target: nv_app.into(),
            args: String::new(),
        });
    } else if check_exe(nv_gfe) {
        apps.push(LocalAppShortcut {
            label: "GeForce Experience".into(),
            short_tag: "NV".into(),
            description: "Installed NVIDIA GPU utility".into(),
            target: nv_gfe.into(),
            args: String::new(),
        });
    } else if check_exe(nv_cp) {
        apps.push(LocalAppShortcut {
            label: "NVIDIA Control Panel".into(),
            short_tag: "NV".into(),
            description: "NVIDIA display & 3D driver settings".into(),
            target: nv_cp.into(),
            args: String::new(),
        });
    }

    if check_exe(r"C:\Windows\System32\DTS\PC\APO4x\DtsApo4Service.exe") {
        apps.push(LocalAppShortcut {
            label: "Sound Settings".into(),
            short_tag: "DTS".into(),
            description: "Windows audio & DTS APO4 device output".into(),
            target: "ms-settings:sound".into(),
            args: String::new(),
        });
    }

    let tm = r"C:\Windows\System32\Taskmgr.exe";
    if check_exe(tm) {
        apps.push(LocalAppShortcut {
            label: "Task Manager".into(),
            short_tag: "TM".into(),
            description: "Windows processes & performance monitor".into(),
            target: tm.into(),
            args: String::new(),
        });
    }

    let dev = r"C:\Windows\System32\devmgmt.msc";
    if check_exe(dev) {
        apps.push(LocalAppShortcut {
            label: "Device Manager".into(),
            short_tag: "DM".into(),
            description: "Inspect hardware drivers & PCI devices".into(),
            target: dev.into(),
            args: String::new(),
        });
    }

    let pwr = r"C:\Windows\System32\powercfg.cpl";
    if check_exe(pwr) {
        apps.push(LocalAppShortcut {
            label: "Power Options".into(),
            short_tag: "PWR".into(),
            description: "Windows power scheme configuration".into(),
            target: pwr.into(),
            args: String::new(),
        });
    }

    apps
}

pub fn launch_local_app(target: &str, args: &str) -> Result<(), String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let is_uri = target.starts_with("ms-settings:");
    if !is_uri && !std::path::Path::new(target).exists() {
        return Err(format!("Executable not found: {target}"));
    }
    let t: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    let a: Vec<u16> = args.encode_utf16().chain(Some(0)).collect();
    // SAFETY: Standard ShellExecuteW launch of verified local system utility.
    let res = unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("open"),
            PCWSTR(t.as_ptr()),
            if args.is_empty() { PCWSTR::null() } else { PCWSTR(a.as_ptr()) },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        Err(format!("Failed to launch utility (code {})", res.0 as isize))
    } else {
        Ok(())
    }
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

