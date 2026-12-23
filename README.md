# RustSense 1.0.0

**Independent, ultra-lightweight native Win32 + Direct2D + DirectWrite hardware-control utility for Windows 10/11.**  
Developed by [`l3tchupkt`](https://github.com/l3tchupkt/rustsense) • MIT License.

> **Disclaimer:** RustSense is an independent clean-room utility and is **not** affiliated with Acer Inc. It never modifies BIOS, EC firmware, or installed OEM software, and never loads raw port I/O drivers (`inpoutx64.dll`).

---

## Screenshots

![RustSense 1.0.0 Home](docs/screenshots/home.png)

| Scenario | Personal Settings | Checkup | Monitoring |
|---|---|---|---|
| ![Scenario](docs/screenshots/scenario.png) | ![Personal Settings](docs/screenshots/settings.png) | ![Checkup](docs/screenshots/checkup.png) | ![Monitoring](docs/screenshots/monitoring.png) |

| Installed Utilities (`Apps`) |
|---|
| ![Apps](docs/screenshots/apps.png) |

---

## Features

- **Home** — Official RustSense emblem, toggleable `GPU | CPU` segmented frequency dial, compact hardware summary (`CPU/GPU Fan RPM`, `RAM`, `GPU Power`, `Battery`), active `System Mode`, and stacked `GPU` / `CPU` / `System` thermal gauges.
- **Scenario** — Profile manager (`Daily Use`, `Gaming`, `Quiet Occasion`, plus `+ Custom` / `Clone` / `Rename` / `Del`) with three tabs:
  - **Mode:** `Quiet`, `Balanced`, `Performance`, `Turbo` tiles + live GPU/CPU circular gauges (applied via Windows power schemes — OS Managed).
  - **Fan Control:** `Auto` / `Max` / `Custom` / `Restore Auto`, fixed-speed sliders, interactive draggable curve editor (`Silent` / `Balanced` / `Aggressive`), live CPU temperature line, safety floor (30%), and emergency thermal override (`92°C` CPU / `86°C` GPU).
  - **Advanced Settings:** 8 DTS Audio presets, Windows power schemes, and explicit `Unsupported` feature gates (`GPU Overclocking`, `LCD Overdrive`).
- **Personal Settings** — Category rail (`Battery & Charge`, `Screen`, `Keyboard`, `System`) with orange toggles, wrapped descriptions, startup registration (`HKCU\...\Run`), tray behavior, `°C`/`°F`, sampling interval, accent palette, and log level. Firmware-managed OEM options are displayed transparently without fake switches.
- **Checkup** — `Checkup All` and per-component checks with timestamps for `Battery`, `Storage` (real `GetDiskFreeSpaceExW` capacity + CIM `Get-PhysicalDisk` health), and `RAM`, alongside `System Specifications` and read-only diagnostic notices.
- **Monitoring** — Live `GPU` and `CPU` panels (temperature/utilization graphs, fan RPM, core clock, GPU power) plus `System` panel (temperature trend, RAM freq/usage, Ethernet & Wi-Fi Kbps). Supports `1m`/`5m`/`15m`/`1h` windows, `Pause`/`Resume`, `Clear`, `Export CSV`, and crosshair hover inspection. Empty graphs display `Waiting for telemetry samples...` rather than fabricated data.
- **Apps (`Installed Utilities`)** — Dynamically discovered local hardware and Windows utilities (`NVIDIA App`, `Sound Settings`, `Task Manager`, `Device Manager`, `Power Options`) with pre-launch path verification.
- **Right Sidebar (collapsible via `F9`)** — Active `Scenario Profile`, 3×2 live `Monitoring` tiles, real GitHub Releases `Live Update` checker, and `App Shortcut` launcher.
- **Compact Mode (`380 × 420`)** — Minimal floating hardware readout with quick fan mode buttons.

---

## Measured Benchmarks (Acer Nitro ANV15-52, Windows 11, 1080p)

All numbers measured directly on this machine (6 s warm-up, 5 s idle window):

| Metric | **RustSense 1.0.0** | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|
| **UI Working Set RAM** | **40.59 MB** | 531.3 MB | 889.8 MB |
| **Service Working Set RAM** | **7.03 MB** | — | ~358 MB (15 bg procs) |
| **Combined Working Set** | **47.63 MB** | — | 889.8 MB |
| **Combined Private Commit** | **24.16 MB** (UI 22.43 / Svc 1.73) | 585.7 MB | 729.4 MB |
| **5 s Idle CPU (UI / Svc)** | **0.250 s / 0.000 s** | 0.031 s | 0.031 s |
| **UI Window Startup** | **142 ms** | — | — |
| **Service Pipe Ready** | **782 ms** | — | — |
| **IPC `GetTelemetry` Avg** | **15.83 ms** | — | — |
| **Threads (UI / Svc)** | **17 / 6** | 136 | 232 |
| **Handles (UI / Svc)** | **252 / 91** | — | — |
| **Binary Size (UI / Svc)** | **1.49 MB / 1.06 MB** | Electron + 132 MB `app.asar` | 19 services |
| **Runtime Dependencies** | **Native Win32 + D2D SW** (0 browser / 0 GPU compiler DLLs) | Chromium / ANGLE | — |

Stability:
- **18 rapid tab switches:** UI remained responsive (`17` threads, zero handle leaks).
- **Service disconnect:** Killing `rustsense-service.exe` left `rustsense.exe` alive and responsive.
- **Release `--mock` guard:** Release binaries refuse `--mock` and stay strictly in live hardware mode.

---

## Supported Hardware & Compatibility

Primary validated platform: **Acer Nitro ANV15-52** (`i5-13420H`, `RTX 5050 Laptop GPU`, `16 GB DDR4-3200`, `WD PC SN740 NVMe`, `BIOS V1.60`, Windows 11 Home 26300).

| Feature | Status | Notes |
|---|---|---|
| CPU/GPU/System telemetry & fan RPM | Verified | Local monitoring service + `nvidia-smi`/NVML |
| Storage capacity & health | Verified | `GetDiskFreeSpaceExW` + `Get-PhysicalDisk` |
| Battery charge, AC state, cycle count | Verified | Design capacity not exposed by firmware |
| Performance modes | OS Managed | Windows power schemes (`powercfg`) |
| Fan control & curves | Supported | Safety floor 30%, emergency thermal override |
| DTS Audio & device toggles | Supported | 8 presets, Display Power Saver, Sticky/Win keys, Backlight 30s |
| Optimized Battery Charging (80% cap) | Firmware Managed | Read-only status; OEM encrypted channel |
| GPU Overclocking / LCD Overdrive | Unsupported | Disabled/absent in ANV15-52 firmware |

See [`docs/COMPATIBILITY_MATRIX.md`](docs/COMPATIBILITY_MATRIX.md) and [`docs/REVERSE_ENGINEERING_REPORT.md`](docs/REVERSE_ENGINEERING_REPORT.md).

---

## Architecture

```
rustsense.exe (Win32 + Direct2D SW + DirectWrite + Tray + Settings)
   │
   ▼  Local Named Pipe IPC (\\.\pipe\rustsense_ipc_v1, PIPE_REJECT_REMOTE_CLIENTS)
rustsense-service.exe (independent daemon, ~7.0 MB RAM, 6 threads)
   ├── Live hardware backend (Acer local services + nvidia-smi + Win32 APIs)
   └── Native Windows fallback backend (when OEM services are unavailable)
```

Production release builds disable mock providers completely (`cfg!(debug_assertions)` only).

---

## Installation & Usage

1. Place `rustsense.exe` and `rustsense-service.exe` in the same folder (e.g. `C:\Program Files\RustSense\`).
2. Run `rustsense.exe`. It connects automatically to `rustsense-service.exe` (spawning it if not already running).
3. Keyboard shortcuts: `1`–`6` switch views, `Tab` cycles views, `F9` toggles the right sidebar.
4. User settings and profiles are stored in `%APPDATA%\RustSense\`. Upgrading from `v0.4.0` automatically migrates configs and preserves `.v0.bak.json` backups.

---

## Build from Source

Requires Rust stable (MSVC toolchain) and Windows 10/11 SDK (`rc.exe` for icon/version embedding).

```powershell
# Run workspace unit & integration tests (includes config migration tests)
cargo test --workspace

# Build optimized release binaries with embedded icon & 1.0.0.0 metadata
cargo build --release --workspace
```

---

## Troubleshooting

- **Disconnected status:** Ensure `rustsense-service.exe` sits beside `rustsense.exe`, or click `Disconnected — click to retry` in the status bar.
- **GPU temperature shows `--`:** Confirm NVIDIA drivers and `nvidia-smi` are installed and accessible.
- **Checkup shows `Capacity OK` / `SMART unavailable`:** Windows could not retrieve SMART data for that volume without vendor drivers or elevation.
- **Update check says unable to reach server:** Requires outbound HTTPS to `api.github.com` and `curl.exe` (included in Windows 10/11).

---

## Security & Privacy

- **100% local telemetry:** Zero analytics, tracking, or cloud uploads.
- **No unsafe drivers:** Never loads `inpoutx64.dll` or writes undocumented EC registers.
- **Local-only IPC:** Named pipe created with `PIPE_REJECT_REMOTE_CLIENTS`.
- **Network usage:** Only occurs when you explicitly click **Check Now** in `Live Update`.

---

## Documentation

- [`CHANGELOG.md`](CHANGELOG.md)
- [`docs/RELEASE_NOTES_1.0.0.md`](docs/RELEASE_NOTES_1.0.0.md)
- [`docs/UI_SPEC_V4.md`](docs/UI_SPEC_V4.md)
- [`docs/REVERSE_ENGINEERING_REPORT.md`](docs/REVERSE_ENGINEERING_REPORT.md)
- [`docs/COMPATIBILITY_MATRIX.md`](docs/COMPATIBILITY_MATRIX.md)

## License

MIT © 2026 `l3tchupkt`
