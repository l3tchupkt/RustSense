# RustSense v0.3.0

**Independent, ultra-lightweight native Win32 + Direct2D + DirectWrite hardware-control replacement for Acer NitroSense on Windows 10/11.**  
Developed by [`l3tchupkt`](https://github.com/l3tchupkt/rustsense) • Licensed under MIT.

> **Disclaimer:** RustSense is an independent clean-room utility and is **not** affiliated with or trademarked by Acer Inc. It never modifies BIOS, EC firmware, or installed NitroSense files, and never loads raw port I/O drivers (`inpoutx64.dll`).

---

## Screenshots

![RustSense v0.3.0 Home](docs/screenshots/home.png)

| Scenario | Fan Control | Monitoring | System Information |
|---|---|---|---|
| ![Scenario](docs/screenshots/scenario.png) | ![Fan Control](docs/screenshots/fan_control.png) | ![Monitoring](docs/screenshots/monitoring.png) | ![System Information](docs/screenshots/system_info.png) |

---

## Measured Benchmark (Acer Nitro ANV15-52, Windows 11)

All numbers measured directly on this machine with identical methodology:

| Metric | v0.3.0 Target | **RustSense v0.3.0** | RustSense v0.2.0 | RustSense v0.1.0 (`egui`) | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|---:|---:|---:|
| **UI Working Set RAM** | ≤ 35 MB | **34.75 MB** | 33.96 MB | 117.12 – 183.9 MB | 531.3 MB | 889.8 MB |
| **Service Working Set RAM** | ≤ 10 MB | **7.00 MB** | 6.99 MB | 6.90 MB | — | ~358 MB (15 bg procs) |
| **Combined Working Set** | **≤ 50 MB** | **41.75 MB** | 40.95 MB | — | — | 889.8 MB |
| **Combined Private Commit** | Tracked | **21.46 MB** (UI 19.79 / Svc 1.67) | 19.67 MB | 157.17+ MB | 585.7 MB | 729.4 MB |
| **5 s Idle CPU (UI / Svc)** | ~0% | **0.000 s / 0.000 s** | 0.156 s / 0.000 s | 0.031 s / 0.000 s | 0.031 s | 0.031 s |
| **UI Startup Time** | < 500 ms | **231 ms** | 138 ms | 197 ms | — | — |
| **Threads (UI / Svc)** | Minimal | **15 / 6** | 17 / 6 | 27 / 6 | 136 | 232 |
| **Handles (UI / Svc)** | Minimal | **249 / 91** | 247 / 91 | 550 / 91 | — | — |
| **Binary Size (UI / Svc)** | Minimal | **1.08 MB / 0.96 MB** | 1.05 MB / 0.95 MB | 3.94 MB / 0.91 MB | Electron + 132 MB `app.asar` | 19 services |
| **`Cargo.lock` Crates** | Minimal | **60** | 60 | 413 | 6,447 files | — |
| **GPU Compiler DLLs** | None | **0** (D2D SW + WARP) | 0 | 4 (~320 MB mapped) | Chromium/ANGLE | — |

Stability checks on v0.3.0:
- **18 rapid tab switches:** UI stayed live at `35.66 MB` WS / `15` threads (no leaks).
- **Service disconnect:** Killing `rustsense-service.exe` left `rustsense.exe` alive and responsive.

---

## Key Features in v0.3.0

- **Interactive Home** — Clickable CPU/GPU dials (jump to Monitoring focus), clickable Fan RPM (jump to Fan Control), clickable Battery (jump to System Info), customizable secondary metric toggles (`RAM`, `SYS`, `PWR`, `BAT`), collapsible thermal trend sparkline, and explicit `Live` / `Stale` / `N/A` sensor validity indicator.
- **Scenario Management** — `Daily Use`, `Gaming`, `Quiet Occasion`, plus custom profiles: **Create**, **Clone**, **Rename**, **Delete**, inline **Perf** & **Fan** pill editing, Windows Power Plan switching, and honest partial-apply error reporting.
- **Interactive Fan Curve Editor** — Draggable control points with monotonic temperature enforcement, **`+ Pt` / `- Pt`**, **`Reset`**, **`Apply Curve`**, **`Restore Auto`**, **`Silent` / `Balanced` / `Aggressive`** presets, live vertical CPU temperature indicator line, and **`Saved` / `Pending` / `Active`** state badges. Thermal emergency override (`92 °C` CPU / `86 °C` GPU) remains active in the service independently of UI visibility.
- **Efficient Telemetry Engine** — Compact `TelemetryPoint` ring buffer (~60 B/sample, up to **3,600 samples / 1 hour** ≈ 216 KB max), centralized service `SamplingMode` scheduler (`Normal`, `ActiveControl`, `Background`, `Minimized`), zero-allocation polyline scratch rendering, partial dirty-rect invalidation (skips static sidebar and background tabs).
- **Monitoring Controls** — Time windows (`1m`, `5m`, `15m`, `1h`), Zoom (`-`/`+`), `Pause`/`Resume`, `Clear`, `Export CSV`, 10 toggleable series, and live crosshair tooltip with exact values and UTC timestamps.
- **Compact Mode (`380 × 420`)** — Shows only CPU/GPU temp & usage, fan RPMs, RAM, active profile, power state, quick fan mode & profile buttons.
- **Personal Settings** — Launch at startup (`HKCU\...\Run`), minimize to tray, start minimized, compact mode, `°C`/`°F`, refresh interval, accent theme, log level, plus verified device controls (DTS Audio, Backlight 30s, Win Key Lock, Sticky Keys, Display Power Saver).

---

## Architecture

```
rustsense.exe (Win32 + Direct2D SW + DirectWrite + Tray + Settings)
   │
   ▼  Named Pipe IPC (\\.\pipe\rustsense_ipc_v1, PIPE_REJECT_REMOTE_CLIENTS)
rustsense-service.exe (independent daemon, 7.0 MB RAM, 6 threads)
   ├── AcerServiceBackend (127.0.0.1:46933/46753 + nvidia-smi + Win32)
   ├── NativeWindowsBackend (fallback if Acer services absent)
   └── MockBackend (--mock dev/test mode)
```

Docs: [`UI_ARCHITECTURE_V2.md`](docs/UI_ARCHITECTURE_V2.md) • [`REVERSE_ENGINEERING_REPORT.md`](docs/REVERSE_ENGINEERING_REPORT.md) • [`COMPATIBILITY_MATRIX.md`](docs/COMPATIBILITY_MATRIX.md)

---

## Build & Run

```powershell
# Run workspace tests
cargo test --workspace

# Build optimized release binaries
cargo build --release --workspace

# Launch UI (live hardware)
.\target\release\rustsense.exe

# Launch UI (simulated mock mode)
.\target\release\rustsense.exe --mock

# Run background service standalone
.\target\release\rustsense-service.exe
```

Keyboard shortcuts: `1`–`6` switch views, `Tab` cycles views.

## License

MIT © 2026 `l3tchupkt`
