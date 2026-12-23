use rustsense_core::{GpuInfo, MemoryStickInfo, StorageDeviceInfo, SystemInfo};
use rustsense_hardware::{command_no_window, win32::read_display_mode};
use rustsense_power::list_power_plans;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckItem {
    pub component: String,
    pub status: String,
    pub detail: String,
}

/// Collects static hardware inventory once (avoiding redundant WMI/CIM polling).
pub fn collect_system_info() -> SystemInfo {
    let mut info = query_system_info_cim().unwrap_or_default();
    if let Some((w, h, hz)) = read_display_mode() {
        info.display_resolution = format!("{w} × {h}");
        info.display_refresh_hz = Some(hz);
    }
    if let Ok(plans) = list_power_plans() {
        if let Some(active) = plans.into_iter().find(|p| p.active) {
            info.active_power_plan = active.name;
        }
    }
    info
}

pub fn run_health_checkup(
    info: &SystemInfo,
    battery_health_pct: Option<f32>,
    battery_cycles: Option<u32>,
) -> Vec<HealthCheckItem> {
    let mut items = Vec::new();
    let batt_status = match battery_health_pct {
        Some(pct) if pct >= 80.0 => (
            "Good",
            format!(
                "{pct:.1}% capacity remaining ({} cycles)",
                battery_cycles.unwrap_or(0)
            ),
        ),
        Some(pct) if pct >= 60.0 => (
            "Fair",
            format!("{pct:.1}% capacity remaining — consider calibration"),
        ),
        Some(pct) => (
            "Attention",
            format!("{pct:.1}% capacity remaining — battery wear detected"),
        ),
        None => (
            "Info",
            format!(
                "Design capacity unavailable ({} cycles recorded)",
                battery_cycles.unwrap_or(0)
            ),
        ),
    };
    items.push(HealthCheckItem {
        component: "Battery".into(),
        status: batt_status.0.into(),
        detail: batt_status.1,
    });

    for disk in &info.storage {
        let status = if disk.health_status.trim().is_empty() {
            "Unknown".into()
        } else {
            disk.health_status.clone()
        };
        items.push(HealthCheckItem {
            component: format!("Storage ({})", disk.model),
            status,
            detail: format!(
                "{:.0} GB {} ({})",
                disk.size_gb, disk.media_type, disk.firmware
            ),
        });
    }

    items.push(HealthCheckItem {
        component: "Memory".into(),
        status: "Good".into(),
        detail: format!(
            "{:.1} GB installed across {} DIMM slot(s)",
            info.total_memory_gb,
            info.memory.len()
        ),
    });

    items
}

fn query_system_info_cim() -> Option<SystemInfo> {
    let script = r#"
$cs = Get-CimInstance Win32_ComputerSystem
$bb = Get-CimInstance Win32_BaseBoard
$bios = Get-CimInstance Win32_BIOS
$os = Get-CimInstance Win32_OperatingSystem
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object {
    [pscustomobject]@{
        name = $_.Name
        vendor = if ($_.PNPDeviceID -match 'VEN_10DE') { 'NVIDIA' } elseif ($_.PNPDeviceID -match 'VEN_8086') { 'Intel' } elseif ($_.PNPDeviceID -match 'VEN_1002') { 'AMD' } else { 'Other' }
        driver_version = $_.DriverVersion
        pnp_id = $_.PNPDeviceID
        vram_mb = if ($_.AdapterRAM) { [math]::Round($_.AdapterRAM / 1MB) } else { $null }
        is_discrete = ($_.PNPDeviceID -match 'VEN_10DE')
    }
})
$mem = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
    [pscustomobject]@{
        manufacturer = ($_.Manufacturer -replace '\s+$','')
        part_number = ($_.PartNumber -replace '\s+$','')
        capacity_gb = [math]::Round($_.Capacity / 1GB, 1)
        speed_mhz = [uint32]$_.ConfiguredClockSpeed
        locator = $_.DeviceLocator
    }
})
$pd = @(Get-PhysicalDisk -ErrorAction SilentlyContinue)
$disks = @(Get-CimInstance Win32_DiskDrive | ForEach-Object {
    $m = $_.Model
    $match = $pd | Where-Object { $m -like "*$($_.FriendlyName)*" -or $_.FriendlyName -like "*$m*" } | Select-Object -First 1
    [pscustomobject]@{
        model = $m
        media_type = if ($match) { [string]$match.MediaType } else { $_.MediaType }
        interface_type = $_.InterfaceType
        size_gb = [math]::Round($_.Size / 1GB, 1)
        health_status = if ($match) { [string]$match.HealthStatus } else { $_.Status }
        firmware = $_.FirmwareRevision
        temperature_c = $null
        wear_pct = $null
    }
})
$dispMax = (Get-CimInstance Win32_VideoController | Where-Object { $_.MaxRefreshRate -gt 0 } | Select-Object -First 1).MaxRefreshRate
[pscustomobject]@{
    manufacturer = $cs.Manufacturer
    model = $cs.Model
    motherboard_vendor = $bb.Manufacturer
    motherboard_product = $bb.Product
    motherboard_version = $bb.Version
    bios_vendor = $bios.Manufacturer
    bios_version = $bios.SMBIOSBIOSVersion
    bios_date = if ($bios.ReleaseDate) { $bios.ReleaseDate.ToString('yyyy-MM-dd') } else { '' }
    os_caption = $os.Caption
    os_version = $os.Version
    os_build = $os.BuildNumber
    cpu_name = $cpu.Name
    cpu_cores = [uint32]$cpu.NumberOfCores
    cpu_threads = [uint32]$cpu.NumberOfLogicalProcessors
    cpu_base_mhz = [uint32]$cpu.MaxClockSpeed
    cpu_max_mhz = [uint32]$cpu.MaxClockSpeed
    gpus = $gpus
    memory = $mem
    total_memory_gb = [math]::Round($cs.TotalPhysicalMemory / 1GB, 2)
    storage = $disks
    active_power_plan = ''
    display_resolution = ''
    display_refresh_hz = $null
    display_max_refresh_hz = $dispMax
} | ConvertTo-Json -Depth 5 -Compress
"#;
    let out = command_no_window("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let parsed: SystemInfo = serde_json::from_str(text.trim()).ok()?;
    Some(parsed)
}

pub fn mock_system_info() -> SystemInfo {
    SystemInfo {
        manufacturer: "Acer".into(),
        model: "Nitro ANV15-52".into(),
        motherboard_vendor: "RPL".into(),
        motherboard_product: "Sportage_RTH".into(),
        motherboard_version: "V1.60".into(),
        bios_vendor: "INSYDE Corp.".into(),
        bios_version: "V1.60".into(),
        bios_date: "2026-04-08".into(),
        os_caption: "Microsoft Windows 11 Home".into(),
        os_version: "10.0.26300".into(),
        os_build: "26300".into(),
        cpu_name: "13th Gen Intel(R) Core(TM) i5-13420H".into(),
        cpu_cores: 8,
        cpu_threads: 12,
        cpu_base_mhz: 2100,
        cpu_max_mhz: 5000,
        gpus: vec![
            GpuInfo {
                name: "Intel(R) UHD Graphics".into(),
                vendor: "Intel".into(),
                driver_version: "32.0.101.6874".into(),
                pnp_id: "PCI\\VEN_8086&DEV_A7A8".into(),
                vram_mb: Some(2048),
                is_discrete: false,
            },
            GpuInfo {
                name: "NVIDIA GeForce RTX 5050 Laptop GPU".into(),
                vendor: "NVIDIA".into(),
                driver_version: "616.92".into(),
                pnp_id: "PCI\\VEN_10DE&DEV_2D98".into(),
                vram_mb: Some(8151),
                is_discrete: true,
            },
        ],
        memory: vec![MemoryStickInfo {
            manufacturer: "A-DATA Technology".into(),
            part_number: "AO1P32NCSV1-BWFS".into(),
            capacity_gb: 16.0,
            speed_mhz: 3200,
            locator: "Controller1-ChannelA-DIMM0".into(),
        }],
        total_memory_gb: 15.7,
        storage: vec![StorageDeviceInfo {
            model: "NVMe WD PC SN740 SDDQNQD-512G-1014".into(),
            media_type: "SSD".into(),
            interface_type: "SCSI".into(),
            size_gb: 476.9,
            health_status: "Healthy".into(),
            firmware: "73101100".into(),
            temperature_c: None,
            wear_pct: None,
        }],
        active_power_plan: "Balanced".into(),
        display_resolution: "1920 × 1080".into(),
        display_refresh_hz: Some(165),
        display_max_refresh_hz: Some(165),
    }
}
