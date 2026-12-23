# RustSense v0.2.0

**Independent, ultra-lightweight native Win32 + Direct2D + DirectWrite replacement for Acer NitroSense on Windows 10/11.**  
Developed by [`l3tchupkt`](https://github.com/l3tchupkt/rustsense) • Licensed under MIT.

> **Disclaimer:** RustSense is an independent clean-room utility and is **not** affiliated with or trademarked by Acer Inc. It never modifies BIOS, EC firmware, or installed NitroSense files, and never loads raw port I/O drivers (`inpoutx64.dll`).

---

## Screenshots

![RustSense v0.2.0 Home](docs/screenshots/home.png)

| Fan Control | Monitoring | System Information |
|---|---|---|
| ![Fan Control](docs/screenshots/fan_control.png) | ![Monitoring](docs/screenshots/monitoring.png) | ![System Information](docs/screenshots/system_info.png) |

---

## Measured Benchmark (Acer Nitro ANV15-52, Windows 11)

All numbers measured directly on this machine using identical methodology (no fabricated figures):

| Metric | Target | **RustSense v0.2.0** (`Win32+D2D`) | RustSense v0.1.0 (`egui/GL`) | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|---:|---:|
| **UI Working Set RAM** | < 40 MB | **34.28 MB** | 117.12 – 183.9 MB | 531.3 MB | 889.8 MB |
| **UI Private Commit** | — | **20.14 MB** | 157.17 – 217.0 MB | 585.7 MB | 729.4 MB |
| **Service Working Set RAM** | < 10 MB | **6.99 MB** | 6.90 MB | — | ~358 MB (15 bg procs) |
| **Service Private Commit** | — | **1.43 MB** | 1.45 MB | — | — |
| **5 s Idle CPU (UI / Service)** | ~0% | **0.000 s / 0.000 s** | 0.031 s / 0.000 s | 0.031 s | 0.031 s |
| **UI Startup Time** | < 500 ms | **216 ms** | 197 ms | — | — |
| **Service Pipe Ready** | Fast | **1,152 ms** | 3,238 ms | — | — |
| **UI Binary Size** | Minimal | **1.05 MB** | 3.94 MB | Electron + 132 MB `app.asar` | 19 services |
| **Service Binary Size** | Minimal | **0.95 MB** | 0.91 MB | — | — |
| **Threads (UI / Service)** | Minimal | **17 / 6** | 27 / 6 | 136 | 232 |
| **Handles (UI / Service)** | Minimal | **247 / 91** | 550 / 91 | — | — |
| **`Cargo.lock` Crates** | Minimal | **60** | 413 | 6,447 files | — |
| **GPU Compiler DLLs** | None | **0** (D2D SW + WARP) | `nvgpucomp64` (106 MB), `nvwgf2umx` (86 MB), `igc64` (82 MB), `nvoglv64` (47 MB) | Chromium/ANGLE | — |

---

## Architecture

Strict process separation — the UI performs **zero** direct hardware, WMI, NVML, or OpenGL calls:

```
rustsense.exe (Win32 + Direct2D SW + DirectWrite + Tray + Settings)
   │
   ▼  Named Pipe IPC (\\.\pipe\rustsense_ipc_v1, PIPE_REJECT_REMOTE_CLIENTS)
rustsense-service.exe (independent daemon, 7 MB RAM, 6 threads)
   ├── AcerServiceBackend (127.0.0.1:46933/46753 + nvidia-smi + Win32)
   ├── NativeWindowsBackend (fallback if Acer services absent)
   └── MockBackend (--mock dev/test mode)
```

See:
- [`docs/UI_ARCHITECTURE_V2.md`](docs/UI_ARCHITECTURE_V2.md) — v0.2.0 migration plan, root-cause DLL audit, and design decisions.
- [`docs/REVERSE_ENGINEERING_REPORT.md`](docs/REVERSE_ENGINEERING_REPORT.md) — Phase 1 NitroSense 5.1.392.0 analysis on ANV15-52.
- [`docs/COMPATIBILITY_MATRIX.md`](docs/COMPATIBILITY_MATRIX.md) — verified vs supported vs unsupported capabilities.

---

## Navigation & Features

- **Home** — Compact CPU & GPU radial clock/temp dials, RAM, chassis temp, GPU power/VRAM, battery, quick Scenario & Fan strip, live thermal trend sparkline. Shows `N/A` for unavailable sensors.
- **Scenario** — Daily Use, Gaming, Quiet Occasion, and custom profile create/apply/delete. Maps performance modes honestly to Windows Power Plans (`OS Managed`).
- **Fan Control** — Live CPU/GPU RPM, `Auto`/`Max`/`Custom`/`Restore Auto`, safety-clamped sliders (30% floor, emergency override at 92 °C CPU / 86 °C GPU), draggable curve points with `Silent`/`Balanced`/`Aggressive` presets.
- **Monitoring** — Lightweight Direct2D line charts (300-sample ring buffer) with toggleable metrics and CSV export.
- **Personal Settings** — Launch at startup (`HKCU\...\Run`), minimize to tray, start minimized, compact mode (`420×540`), `°C`/`°F`, refresh interval, accent theme (`Nitro Red`/`Amber`/`Slate Blue`), log level, plus verified device toggles (DTS Audio, Backlight 30s, Win Key Lock, Sticky Keys, Display Power Saver).
- **System Information** — Cached hardware/firmware table, one-click Device Checkup, and honest Capability Matrix.

Keyboard shortcuts: `1`–`6` switch views, `Tab` cycles views.

---

## Build & Run

```powershell
# Run all workspace tests
cargo test --workspace

# Build optimized release binaries
cargo build --release --workspace

# Launch desktop UI (auto-connects to or launches rustsense-service.exe)
.\target\release\rustsense.exe

# Launch in simulated development mode
.\target\release\rustsense.exe --mock

# Run background service standalone
.\target\release\rustsense-service.exe
```

## License

MIT © 2026 `l3tchupkt`
