//! Safe wrappers over native Windows APIs (`windows-sys`).

use rustsense_core::BatterySnapshot;

#[derive(Default)]
pub struct CpuUsageSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuUsageSampler {
    pub fn new() -> Self {
        let mut s = Self::default();
        let _ = s.sample();
        s
    }

    #[cfg(windows)]
    pub fn sample(&mut self) -> f32 {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetSystemTimes;

        let mut idle = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut kernel = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut user = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };

        // SAFETY: Output pointers refer to valid stack-allocated FILETIME structs.
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            return 0.0;
        }
        let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | (f.dwLowDateTime as u64);
        let i = ft(idle);
        let k = ft(kernel);
        let u = ft(user);

        if !self.initialized {
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            self.initialized = true;
            return 0.0;
        }

        let di = i.saturating_sub(self.prev_idle);
        let dk = k.saturating_sub(self.prev_kernel);
        let du = u.saturating_sub(self.prev_user);
        self.prev_idle = i;
        self.prev_kernel = k;
        self.prev_user = u;

        let total = dk.saturating_add(du);
        if total == 0 {
            return 0.0;
        }
        let busy = total.saturating_sub(di);
        ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
    }

    #[cfg(not(windows))]
    pub fn sample(&mut self) -> f32 {
        0.0
    }
}

/// Returns `(usage_pct, used_mb, total_mb)`.
#[cfg(windows)]
pub fn read_memory_status() -> (f32, f32, f32) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut stat: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    stat.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `dwLength` is set and `stat` is valid writable memory.
    let ok = unsafe { GlobalMemoryStatusEx(&mut stat) };
    if ok == 0 || stat.ullTotalPhys == 0 {
        return (0.0, 0.0, 0.0);
    }
    let total_mb = stat.ullTotalPhys as f32 / (1024.0 * 1024.0);
    let avail_mb = stat.ullAvailPhys as f32 / (1024.0 * 1024.0);
    let used_mb = (total_mb - avail_mb).max(0.0);
    let pct = (used_mb / total_mb * 100.0).clamp(0.0, 100.0);
    (pct, used_mb, total_mb)
}

#[cfg(not(windows))]
pub fn read_memory_status() -> (f32, f32, f32) {
    (0.0, 0.0, 0.0)
}

#[cfg(windows)]
pub fn read_power_status() -> BatterySnapshot {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut sps: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: Valid stack-allocated output struct.
    let ok = unsafe { GetSystemPowerStatus(&mut sps) };
    if ok == 0 {
        return BatterySnapshot::default();
    }
    let present = (sps.BatteryFlag & 128) == 0;
    let charging = (sps.BatteryFlag & 8) != 0;
    let percent = (sps.BatteryLifePercent <= 100).then_some(sps.BatteryLifePercent);
    BatterySnapshot {
        present,
        percent,
        ac_online: sps.ACLineStatus == 1,
        charging,
        ..Default::default()
    }
}

#[cfg(not(windows))]
pub fn read_power_status() -> BatterySnapshot {
    BatterySnapshot::default()
}

/// Reads the primary display's current `(width, height, refresh_hz)`.
#[cfg(windows)]
pub fn read_display_mode() -> Option<(u32, u32, u32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };

    let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
    dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    // SAFETY: Null device name queries primary display; `dmSize` initialized.
    let ok = unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) };
    if ok == 0 {
        return None;
    }
    Some((dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency))
}

#[cfg(not(windows))]
pub fn read_display_mode() -> Option<(u32, u32, u32)> {
    None
}

/// Reads a string value from `HKLM\<subkey>\<value>`.
#[cfg(windows)]
pub fn read_hklm_string(subkey: &str, value_name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

    let subkey_w: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let val_w: Vec<u16> = value_name.encode_utf16().chain(Some(0)).collect();
    let mut size: u32 = 512;
    let mut buf = vec![0u16; (size / 2) as usize];

    // SAFETY: Null-terminated UTF-16 strings and properly sized buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey_w.as_ptr(),
            val_w.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..len]))
}

#[cfg(not(windows))]
pub fn read_hklm_string(_subkey: &str, _value_name: &str) -> Option<String> {
    None
}

/// Reads a DWORD value from `HKLM\<subkey>\<value>`.
#[cfg(windows)]
pub fn read_hklm_dword(subkey: &str, value_name: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD,
    };

    let subkey_w: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let val_w: Vec<u16> = value_name.encode_utf16().chain(Some(0)).collect();
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;

    // SAFETY: Null-terminated UTF-16 strings and pointer to u32.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey_w.as_ptr(),
            val_w.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut _,
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

#[cfg(not(windows))]
pub fn read_hklm_dword(_subkey: &str, _value_name: &str) -> Option<u32> {
    None
}
