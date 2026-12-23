# RustSense

**Independent, native, lightweight Rust replacement for Acer NitroSense on Windows 10/11.**  
Developed by [`l3tchupkt`](https://github.com/l3tchupkt/rustsense) • Licensed under MIT.

> **Disclaimer:** RustSense is an independent clean-room project and is **not** affiliated with, endorsed by, or trademarked by Acer Inc. It never modifies BIOS, EC firmware, or installed NitroSense binaries, and never loads raw port I/O drivers such as `inpoutx64.dll`.

---

## Why RustSense?

Measured idle resource baseline on **Acer Nitro ANV15-52** (`NitroSense 5.1.392.0`):

| Metric | RustSense Service | RustSense UI | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|---:|
| Working Set RAM | **6.9 MB** | **183.9 MB** | **531.3 MB** | **889.8 MB** |
| Private Commit | **1.5 MB** | **217.0 MB** | **585.7 MB** | **729.4 MB** |
| 5s Idle CPU Delta | **0.016 s** | **0.000 s** | **0.031 s** | **0.031 s** |
| Threads | **6** | **27** | **136** | **232** |
| Release Binary Size | **0.91 MB** | **3.94 MB** | Electron + 132 MB `app.asar` | 19 services + drivers |

---

## Verified Architecture

RustSense was engineered from direct Phase 1 reconnaissance of an **Acer Nitro ANV15-52** (`Sportage_RTH`, BIOS `V1.60`, `i5-13420H`, `RTX 5050 Laptop GPU`). See [`docs/REVERSE_ENGINEERING_REPORT.md`](docs/REVERSE_ENGINEERING_REPORT.md) and [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

```
rustsense/
├── crates/
│   ├── rustsense-core/       # Core types, capabilities, ring buffer, IPC schema
│   ├── rustsense-hardware/   # HAL: Acer TCP adapter (46933/46753), NVIDIA NVML/SMI, Win32, Mock
│   ├── rustsense-telemetry/  # Adaptive-rate collector, bounded history, stats, CSV export
│   ├── rustsense-fan/        # Fan controller, curves, hysteresis, emergency thermal override
│   ├── rustsense-power/      # Windows Power Plans, battery health & cycle count
│   ├── rustsense-profiles/   # Scenario profiles (Daily Use, Gaming, Quiet Occasion)
│   ├── rustsense-monitor/    # Cached system inventory & device checkup
│   ├── rustsense-service/    # Background daemon with local-only Named Pipe IPC
│   └── rustsense-ui/         # Native dark-mode desktop utility (red accent, live plots)
├── config/                   # Default sampling & fan-safety config
├── docs/                     # Reverse-engineering report, architecture, compatibility matrix
└── benchmarks/               # Live resource-comparison PowerShell script
```

---

## Feature Compatibility Matrix (`Nitro ANV15-52`)

| Feature | Status | Details |
|---|---|---|
| CPU temp / freq / per-core freq / usage | **Verified** | Live from `AcerSysMonitorService` (`:46753`) with Win32 fallback |
| GPU temp / usage / power W / VRAM / clocks | **Verified** | Direct `nvidia-smi` (works even when SysMon reports `0 °C`) |
| CPU & GPU fan RPM | **Verified** | Live RPM readouts from `:46753` |
| RAM usage & speed | **Verified** | Live from `:46753` / `GlobalMemoryStatusEx` |
| Battery %, AC status, health, cycles | **Verified** | Win32 `GetSystemPowerStatus` + `root\wmi:Battery*` |
| Network throughput (Wi-Fi / Ethernet) | **Verified** | Live from `:46753` |
| Fan control (Auto / Max / Custom) | **Supported** | Verified capability; enforces 30% floor & 92 °C/86 °C emergency override |
| Performance modes | **OS Managed** | Maps Quiet/Eco/Balanced/Performance/Turbo to Windows Power Plans (`Operation_Mode_Support=0` in ANV15-52 firmware) |
| DTS Audio modes (8 presets) | **Verified** | `MUSIC`, `MOVIE`, `VOICE`, `STRATEGY`, `RPG`, `SHOOTER`, `CUSTOM_AUDIO`, `AUTOMATIC` |
| Backlight 30s timeout / Win key / Sticky keys | **Verified** | Read/write via `AcerAgentService` (`:46933`) |
| Display Power Saver (60/165 Hz) | **Verified** | Read/write via `AcerSysMonitorService` (`:46753`) |
| GPU Overclocking | **Unsupported** | RTX 5050 (`DEV_2D98`) is not listed in vendor `Nitro ANV15-52.ini` |
| LCD Overdrive | **Unsupported** | Disabled in firmware (`LCD_Overdrive_support = 0`) |
| Custom Boot Logo | **Detected** | Reported (`1920×1080`), read-only in v0.1 |

---

## Build & Run

**Prerequisites:** Windows 10/11 (x64), Rust (stable MSVC toolchain), Visual Studio Build Tools 2022 (C++ workload).

```powershell
# Run tests across all 9 crates
cargo test --workspace

# Build optimized release binaries
cargo build --release --workspace

# Launch desktop UI (live hardware)
.\target\release\rustsense.exe

# Launch desktop UI with simulated mock hardware
.\target\release\rustsense.exe --mock

# Run background IPC service (\\.\pipe\rustsense_ipc_v1)
.\target\release\rustsense-service.exe
```

## Benchmarking Against NitroSense

```powershell
.\benchmarks\benchmark_vs_nitrosense.ps1
```

## Hardware Safety

- Never loads `inpoutx64.dll` or writes undocumented EC registers.
- Fan control clamps custom speeds above safe floors (30% idle, 50% ≥ 70 °C, 70% ≥ 80 °C).
- Emergency thermal override forces **Max** fans if CPU ≥ 92 °C or GPU ≥ 86 °C (with hysteresis recovery).
- Graceful exit restores fans to **Auto** mode.
- Unsupported controls are locked and explicitly labeled `Unsupported`.

## License

MIT © 2026 `l3tchupkt`

