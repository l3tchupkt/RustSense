# RustSense — Phase 1 Reverse-Engineering Report

**Target Machine:** Acer Nitro ANV15-52 (`Sportage_RTH`)  
**Reference Software:** `ULICTekInc.NitroSenseforNotebook_5.1.392.0_x64__nt9dgb7efx6bt`  
**Analyst / Developer:** `l3tchupkt`  
**Date:** 2026-12-23  
**Mode:** Strictly read-only reconnaissance & static/protocol inspection. No Acer firmware, BIOS, EC, or installed NitroSense files were modified.

---

## 1. Host Hardware & Platform Inventory

| Component | Verified Value | Source |
|---|---|---|
| Manufacturer / Model | Acer Nitro ANV15-52 (`x64-based PC`) | `Win32_ComputerSystem` |
| Motherboard | `RPL` / `Sportage_RTH` (`V1.60`) | `Win32_BaseBoard` |
| BIOS / Firmware | `INSYDE Corp.` `V1.60` (`ACRSYS - 2`), released `2026-04-08` | `Win32_BIOS` |
| Operating System | Windows 11 Home Single Language (`10.0.26300`, 64-bit) | `Win32_OperatingSystem` |
| CPU | `13th Gen Intel(R) Core(TM) i5-13420H` (8 cores / 12 logical, base 2100 MHz, max boost 5000 MHz) | `Win32_Processor`, `AcerAgentService` |
| Integrated GPU | `Intel(R) UHD Graphics` (`PCI\VEN_8086&DEV_A7A8&SUBSYS_18541025`, driver `32.0.101.6874`) | `Win32_VideoController` |
| Discrete GPU | `NVIDIA GeForce RTX 5050 Laptop GPU` (`PCI\VEN_10DE&DEV_2D98&SUBSYS_18541025`, driver `32.0.16.1692` / `616.92`, 8151 MiB VRAM) | `Win32_VideoController`, `nvidia-smi` |
| Display Panel | `1920×1080`, 48–165 Hz (`165 Hz` current on AC) | `Win32_VideoController`, Registry |
| RAM | 16 GB DDR4-3200 (`A-DATA Technology`, `AO1P32NCSV1-BWFS`, `16071.9 MB` usable) | `Win32_PhysicalMemory` |
| Storage (Internal) | `NVMe WD PC SN740 SDDQNQD-512G-1014` (512 GB, firmware `73101100`, Healthy) | `Win32_DiskDrive`, `Get-PhysicalDisk` |
| Storage (External) | `cablet USB 3.0 SCSI Disk Device` (320 GB, firmware `0209`, Healthy) | `Win32_DiskDrive` |
| Battery | `AP24A7Q`, design voltage `15.305 V`, full charge `71,425 mWh`, remaining `56,858 mWh` (`79%`), cycle count `26`, AC online | `Win32_Battery`, `root\wmi:Battery*` |
| Network | `MediaTek Wi-Fi 6 MT7920 Wireless LAN Card` | `Get-NetAdapter` |
| Thermal Zones | `\_TZ.TZ01` (ACPI thermal zone, `338.2 K` / `65.05 °C` at read time) | `Win32_PerfFormattedData_Counters_ThermalZoneInformation` |
| Power Plans | `Acer` (`3417ad3e-...`), `Balanced` (`381b4222-...`), `Vuk1lis - Ultimate Power Plan` (`8e617de9-...`, active) | `powercfg /list` |

> **GPU Model Config Note:** `Nitro ANV15-52.ini` in `predatorservice.inf_amd64_8a09d0e3d71194b6` lists OC offsets only for `DEV_25AC`, `DEV_25AD`, and `DEV_28A1` (RTX 2050 / 3050 / 4050 variants). This unit's `DEV_2D98` (RTX 5050 Laptop GPU) is **not listed** in `[OC_GPU]`, which matches `SUPPORT_OVERCLOCKING_MODE_CAPABILITY` returning error/unsupported (`result: "3"`).

---

## 2. Installed NitroSense Architecture

### 2.1 Component Inventory

| Component | Path / Package | Version | Role |
|---|---|---|---|
| **NitroSense UI** (Electron + Angular) | `C:\Program Files\WindowsApps\ULICTekInc.NitroSenseforNotebook_5.1.392.0_x64__nt9dgb7efx6bt\app\NitroSense.exe` | `5.1.392.0` | Electron shell + Angular SPA (`app.asar`, 132 MB) + local `wss://localhost:15150/mqtt` bridge + remote debug port `9993` |
| **SenseOverlay** | `C:\Program Files\NitroSense\SenseOverlay\` | bundled | Separate Electron overlay process (`Ctrl + Nitro` hotkey) |
| **Scheduled Task** | `\NitroSenseLauncher` | — | Startup / hotkey launcher |
| **AASSvc** (`AcerCentralService.exe`) | `DriverStore\...\predatorservice.inf_amd64_8a09d0e3d71194b6\` | `1.2.2109.0` | Spawns `AcerAgentService.exe` (`1.2.2109.2`) & `AcerHardwareService.exe` (`1.2.2109.1`) |
| **AcerLightingService** | `DriverStore\...\predatorservice.inf_amd64_8a09d0e3d71194b6\AcerLightingService.exe` | `1.0.1050.9` | Keyboard/lightbar RGB controller via `AcerECKeyboardController.dll`, `AcerECLightbarController.dll`, `OpenRGB.exe` |
| **ASMSvc** (`AcerSystemCentralService.exe`) | `DriverStore\...\sysmonitorservice.inf_amd64_9a721f842c75068a\x64\` | `1.0.1019.0` | Spawns `AcerSysMonitorService.exe` & `AcerSysHardwareService.exe` |
| **AcerQAAgentSvis** | `C:\Windows\system32\AcerQAAgent.exe` + `C:\Program Files\AcerQAAgent\AQAUserPS.exe` | — | Quick Access (Drogon HTTP/WS on `:5141`): USB power-off charge, Bluelight Shield |
| **AcerCCAgentSvis** | `C:\Windows\system32\AcerCCAgent.exe` + `C:\Program Files\AcerCCAgent\ACCUserPS.exe` | — | Care Center (Drogon HTTP/WS on `:4343`): Battery charge limit, battery health/calibration, device checkup |
| **AcerDIAgentSvis** | `C:\Windows\system32\AcerDIAgent.exe` | — | Device Info (Drogon HTTP/WS on `:4449`): serial/SNID, BIOS, hardware info |
| **AcerServiceSvc** | `DriverStore\...\acerservicecomponent.inf_...\AcerServiceWrapper.exe` | — | Live update / warranty (`https://localhost:15152`, JWT auth) |
| **AcerEZSvc** | `DriverStore\...\ezservicecomponent.inf_...\AcerEZService.exe` | — | Experience Zone web bundle (`https://localhost:19443/exzone`) |
| **Base ACPI Driver** | `AcerApplicationBaseDriver.sys` (`ACPI\1025165F`) | — | Software component parent for Acer services |

### 2.2 Configuration & State Locations

- **App State & Scenarios:** `C:\ProgramData\OEM\NitroSense\ProfilePool\config.json`
- **Pinned Apps:** `C:\ProgramData\OEM\NitroSense\ProfilePool\PinApps.json`
- **Feature Config:** `C:\ProgramData\OEM\NitroSense\Common\Settings.json`
- **GPU OC Table:** `DriverStore\...\predatorservice.inf_...\Nitro ANV15-52.ini`
- **RGB Device Map:** `DriverStore\...\predatorservice.inf_...\RGBDevice.ini` (52 HWIDs including `EC\ACPI1`, `EC\ACPI2`, Chicony/Sunrex/Darfon USB keyboards)
- **Display Power Saver Table:** `DriverStore\...\sysmonitorservice.inf_...\x64\DPS.ini`
- **Quick Access / Care Center Settings:** `C:\ProgramData\Acer\{QA,CC,DI}\settings.json`
- **Registry Keys:**
  - `HKLM\SOFTWARE\Acer\NitroSense` (`Guid`)
  - `HKLM\SOFTWARE\OEM\AcerAgentService`:
    - `Model_Name_1st = "Nitro ANV15-52"`, `Model_Name_1st_brand = "Nitro"`
    - `Operation_Mode_Support = 0`
    - `EC_HID_Support = 1`, `EC_HID_Version = 1536` (`0.6`), `EC_HID_OC_Capability = 4`
    - `AC_Support = 5`, `PD_Support = 1`, `Two_AC_Support = 0`
    - `Customize_POST_Support = 1`, `Resolution = "1920,1080"`
    - `Keyboard_Lang = 3`, `BK_Hotkey_Number = 132`
  - `HKLM\SOFTWARE\OEM\AcerAgentService\AdvanceSettings`:
    - `LCD_Overdrive_support = 0`, `discrete_gpu_support = 1`, `dgpu_mode_capability = 1`
  - `HKLM\SOFTWARE\OEM\AcerAgentService\FanControl`: `CurrentFanMode = 0`
  - `HKLM\SOFTWARE\OEM\AcerAgentService\LightSetting`: `KeyBoardArea = 1`, `KeyBoardColor = 1`
  - `HKLM\SOFTWARE\OEM\AcerSysMonitorService\AdvanceSettings`: `Display_Power_Saver_Ex = 1`, `AutoRefreshRate = 1`, `LastRefreshRate = 165`

### 2.3 Baseline Resource Consumption (Measured on This Machine)

Measured via `Get-Process` while NitroSense was running idle:

| Scope | Process Count | Working Set (MB) | Private Memory (MB) |
|---|---:|---:|---:|
| NitroSense UI (`NitroSense.exe` × 4) | 4 | **538.9 MB** | **593.4 MB** |
| Full Acer + NitroSense service stack | 19 | **900.2 MB** | — |

(Top 3 NitroSense Electron processes alone consumed 166.6 MB, 165.0 MB, and 157.5 MB WS; one renderer had 374.9 MB private commit.)

---

## 3. Discovered IPC & Hardware Interfaces

### 3.1 Named Pipes
- `\\.\pipe\predatorsense_agent_service_` (Agent IPC)
- `\\.\pipe\predatorsense_hardware_service_` (Agent → `AcerHardwareService.exe`)
- `\\.\pipe\AcerLightingService_NamedPipe` (Agent/SysMon → `AcerLightingService.exe`)
- `\\.\pipe\AcerService-sock`

### 3.2 Local TCP / WebSocket Protocol (`AcerAgentService` & `AcerSysMonitorService`)

Verified **both statically** (from `dist/main/main.js` `PSSdkAdapter`) **and dynamically** (live read-only queries against `127.0.0.1:46933` and `127.0.0.1:46753`):

- **Endpoints:**
  - `AcerAgentService`: TCP `127.0.0.1:46933` (commands, capabilities, fan control, modes, audio, keyboard)
  - `AcerSysMonitorService`: TCP `127.0.0.1:46753` (telemetry, display power saver) & `46760`
- **Binary Frame Format (Unencrypted by default):**
  ```
  [0..4]  ASCII magic: "ACER"
  [4..8]  PacketID: little-endian u32
  [8..]   UTF-8 JSON payload
  ```
- **Packet IDs:**
  - `0` = `INITIALIZATION`
  - `10` = `GET_MONITOR_DATA`
  - `20` = `GET_UPDATED_DATA`
  - `30` = `GET_CONNECTED_DEVICE`
  - `40` = `GET_LIGHTING_EFFECT_CAPABILITY`
  - `100` = `SET_DEVICE_DATA`
- **Response Stream Framing:** Concatenated balanced-brace JSON objects (`PSSdkStreamReader`).
- **Enumerations extracted from `main.js`:**
  - `OPERATING_MODE`: `QUIET = 0`, `DEFAULT = 1`, `EXTREME = 4`, `TURBO = 5`, `ECO = 6`
  - `OVERCLOCKING_MODE`: `Default = 0`, `Extreme = 1`, `Turbo = 2`
  - `FAN_MODE`: `Auto = 0`, `Max = 1`, `Custom = 2`
  - `DTS_SOUND_MODE`: `MUSIC = 0`, `MOVIE = 1`, `VOICE = 2`, `STRATEGY = 3`, `RPG = 4`, `SHOOTER = 5`, `CUSTOM_AUDIO = 6`, `AUTOMATIC = 10`
  - `KEYBOARD_LED_TYPE`: `PERKEY = 0`, `ONE_AREA = 1`, `THREE_AREA = 3`, `FOUR_AREA = 4`
- **Packed `SET_DEVICE_DATA` Parameter Schemas (`__packReq`):**
  - `OPERATING_MODE` / `GPU_MODE`: `{ "mode": <int> }`
  - `SOUND_MODE`: `{ "mode": <int>, "function": "DTS" }`
  - `BACKLIGHT_30S` / `STICKY_KEY` / `WIN_KEY` / `LCD_OVERDRIVE` / `BOOT_SOUND` / `AUTO_REFRESH_RATE`: `{ "status": <0|1> }`
  - `FAN_CONTROL`: `{ "mode": <0|1|2>, "custom_fan_data": [{ "fan_custom_auto": <0|1>, "fan_custom_speed": <0..100>, "fan_index": 0, "fan_name": "CPU"|"GPU" }] }`

### 3.3 Underlying Firmware / Hardware Interfaces

1. **ACPI WMI (`root\wmi`):**
   - `AcerGamingFunction` v2.93 — GUID `{7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56}` (ACPI device `ACPI\PNP0C14\APGE`):
     - `SetGamingProfile` (1) / `GetGamingProfile` (3)
     - `SetGamingLED` (2) / `GetGamingLED` (4)
     - `GetGamingSysInfo` (5) — temperatures & fan RPMs
     - `SetGamingRgbKb` (6) / `GetGamingRgbKb` (7)
     - `SetGamingProfileSetting` (8) / `GetGamingProfileSetting` (9)
     - `SetGamingLEDBehavior` (10) / `GetGamingLEDBehavior` (11)
     - `SetGamingLEDColor` (12) / `GetGamingLEDColor` (13)
     - `SetGamingFanBehavior` (14) / `GetGamingFanBehavior` (15)
     - `SetGamingFanSpeed` (16) / `GetGamingFanSpeed` (17)
     - `SetGamingFanTable` (18) / `GetGamingFanTable` (19)
     - `SetGamingKBBacklight` (20) / `GetGamingKBBacklight` (21)
     - `SetGamingMiscSetting` (22) / `GetGamingMiscSetting` (23)
     - `SetCPUOverclockingProfile` (24) / `GetCPUOverclockingProfile` (25)
     - *Note:* Accessing `root\wmi:AcerGamingFunction` instances requires **Administrator / LocalSystem** elevation.
   - `AcerGenericMethod` v2.93 — GUID `{1EA0BC57-521E-461B-A7A9-5D36F141A82A}` (`SetFunction`, `GetFunction`, `GetStorageInformation`).
   - `AcerGenericEvent` v2.93 — GUID `{2E6B3CE2-6A58-4AF2-8767-4640CA8A38E3}` (hardware hotkey & status events).
   - `AcerBiosConfigurationTool` v2.93 — GUID `{4BB53443-488A-430D-A25C-874660E23BDD}`.
2. **I2C HID EC Interface:**
   - Device `ACPI\1025174B\4&A1E5C11&0` with 4 vendor-defined collections (`COL01`–`COL04`).
   - Registry confirms `EC_HID_Support = 1`, `EC_HID_Version = 1536` (`0.6`), `EC_HID_OC_Capability = 4`.
   - `AcerHardwareService.exe` and `AcerECKeyboardController.dll` use `HidD_GetFeature` / `HidD_SetFeature` against `HID\1025174B`.
3. **NVIDIA GPU Interface:**
   - `AcerHardwareService.exe` and `AcerSysHardwareService.exe` call `nvapi64.dll` (`NvAPI_GPU_GetThermalSettings`, `NvAPI_GPU_GetDynamicPstatesInfoEx`, `NvAPI_GPU_GetAllClockFrequencies`, `NvAPI_GPU_GetPstates20`, `NvAPI_Coproc_GetCoprocStatus`).
   - Standard `nvml.dll` / `nvidia-smi` works **unprivileged** and returns live RTX 5050 temperature (`56 °C`), utilization (`76%`), VRAM (`606/8151 MiB`), power draw (`15.56 W`), and clocks (`1110 / 9001 MHz`).
4. **Raw Port I/O (`inpoutx64.dll`):**
   - Present in `predatorservice.inf` package, **not imported** by `AcerHardwareService.exe` or `AcerSysMonitorService.exe` on this model. RustSense will **never** load `inpoutx64.dll` or write undocumented EC registers directly.

---

## 4. Verified Live Capability Matrix (`Nitro ANV15-52`)

Live read-only responses from `127.0.0.1:46933` and `127.0.0.1:46753`:

| Feature | Live Probe Result | Status on ANV15-52 |
|---|---|---|
| Live CPU temp, freq (per-core), usage | `61 °C`, `3453 MHz` (12 cores), `9.58%` | **Supported & Verified** |
| Live System temp (`SYS1`) | `55 °C` | **Supported & Verified** |
| Live CPU & GPU fan RPM | CPU `2826 RPM`, GPU1 `3106 RPM`, SYS1 `2826 RPM` | **Supported & Verified** |
| Live RAM usage & frequency | `61.75%`, `16071.9 MB`, `3200 MHz` | **Supported & Verified** |
| Live Network throughput (Wi-Fi / Ethernet) | `Wi-Fi ↓ 426.1 / ↑ 93.6` | **Supported & Verified** |
| Live GPU telemetry (NVIDIA RTX 5050) | `56 °C`, `76%`, `15.56 W`, `606/8151 MiB` (`nvidia-smi` / NVML) | **Supported & Verified** |
| Fan Control (Auto / Max / Custom CPU & GPU) | `SUPPORT_FAN_CONTROL`: CPU 0–100%, GPU 0–100%; current mode `0` | **Supported (read verified; writes gated safely)** |
| Operating Mode (Quiet / Default / Extreme / Turbo / Eco) | `Operation_Mode_Support = 0`; `SUPPORT_OPERATING_MODE_CAPABILITY` returned `result: "5"` | **Firmware-restricted / uncertain** (use Windows Power Plans + report status honestly) |
| GPU Overclocking | `SUPPORT_OVERCLOCKING_MODE_CAPABILITY` returned `result: "3"`; RTX 5050 (`DEV_2D98`) not in `.ini` | **Unsupported** (do not expose fake controls) |
| GPU Mode (Optimus / Discrete) | `SUPPORT_GPU_MODE = [1]`, `dgpu_mode_capability = 1`, `discrete_gpu_support = 1` | **Supported (detected)** |
| DTS Audio Modes | 8 modes (`MUSIC`, `MOVIE`, `VOICE`, `STRATEGY`, `RPG`, `SHOOTER`, `CUSTOM_AUDIO`, `AUTOMATIC`); active = `10` | **Supported & Verified** |
| Keyboard Lighting | `keyboard_led_type = 1` (`ONE_AREA`), `keyboard_backlight_color_control = 1`, `lightbar_type = 2` | **Supported (detected)** |
| Keyboard Backlight 30s Timeout | `GET_BACKLIGHT_30S`: `status = 0` | **Supported & Verified** |
| Sticky Key / Windows Key Lock | `STICKY_KEY = 0`, `WIN_KEY = 1` | **Supported & Verified** |
| Battery Boost | `GET_BATTERY_BOOST`: `status = 1` | **Supported & Verified** |
| Display Power Saver (Auto 60/165 Hz) | `SUPPORT_DISPLAY_POWER_SAVER = 1`, `LastRefreshRate = 165` | **Supported & Verified** |
| Custom Boot Logo | `SUPPORT_CUSTOM_BOOT_LOGO = [1, "1920,1080"]` | **Supported (detected; read-only display in v1)** |
| LCD Overdrive | `SUPPORT_LCD_OVERDRIVE = [0]`, `LCD_Overdrive_support = 0` | **Unsupported** (hidden/disabled) |
| Battery Telemetry & Health | `79%`, `56858 / 71425 mWh`, `26` cycles, `15.305 V`, AC Online | **Supported & Verified** |
| NVMe Storage Health & Capacity | `WD PC SN740 512GB`, Healthy | **Supported & Verified** |

---

## 5. Analysis Limitations & Uncertainties

1. **REA Static PE Tooling Note:** On this Windows host, REA's built-in PE/ASAR readers returned `RegularFileChangedError` / `artifact_changed` (`boundary: "stable-artifact-read"`) even on copied scratch snapshots, and Ghidra is not configured (`GHIDRA_INSTALL_DIR` unset). Static PE metadata, ASAR extraction, and JS protocol analysis were performed via Python parsers on read-only snapshots of the artifacts.
2. **Unprivileged WMI Access:** Because the reconnaissance session was not elevated (`IsInRole(Administrator) == False`), direct `root\wmi:AcerGamingFunction` method invocations returned no instances. Direct WMI read/write verification is implemented behind a safe runtime capability probe in `rustsense-hardware` and degrades gracefully to the verified Acer Agent/SysMon TCP adapter (`127.0.0.1:46933` / `46753`) or native Windows APIs (`GetSystemTimes`, `GlobalMemoryStatusEx`, `CallNtPowerInformation`, `nvml.dll`/`nvidia-smi`, `WMI`/`CIM`).
3. **Operating Mode on ANV15-52:** `Operation_Mode_Support` is `0` in registry and `SUPPORT_OPERATING_MODE_CAPABILITY` returned error `5`, whereas NitroSense still stores `opMode` (`0`, `1`, `4`) in `config.json`. RustSense clearly distinguishes firmware-supported fan/battery/device controls from Windows power-plan switching (`Balanced`, `Acer`, `Ultimate Performance`).
4. **Acer `QAAgent` / `CCAgent` Encryption:** Ports `5141` (`QuickAccess`) and `4343` (`CareCenter`) use AES encryption (`ENCRYPTION_KEY_A` / `ENCRYPTION_KEY_B`) over WebSocket. RustSense will not hardcode vendor secrets; battery charge limit / USB power-off charge should use documented ACPI/WMI interfaces where available or be cleanly marked as requiring Acer service / firmware confirmation.
5. **Fan Write Safety:** No fan write commands were executed during Phase 1 reconnaissance. `rustsense-fan` enforces strict clamping (Auto, Max, or Custom 30–100% safety floor above critical temperature), thermal override fail-safes (forces Max/Auto if CPU ≥ 92 °C or GPU ≥ 86 °C), and automatic restore-to-Auto on service shutdown or crash recovery.

