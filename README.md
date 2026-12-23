# RustSense v0.4.0

**Independent, ultra-lightweight native Win32 + Direct2D + DirectWrite hardware-control replacement for Acer NitroSense on Windows 10/11.**  
Developed by [`l3tchupkt`](https://github.com/l3tchupkt/rustsense) • Licensed under MIT.

> **Disclaimer:** RustSense is an independent clean-room utility and is **not** affiliated with or trademarked by Acer Inc. It uses its own geometric `RS` emblem, never modifies BIOS, EC firmware, or installed NitroSense files, and never loads raw port I/O drivers (`inpoutx64.dll`).

---

## Screenshots (v0.4.0)

![RustSense v0.4.0 Home](docs/screenshots/home.png)

| Scenario | Personal Settings | Checkup | Monitoring |
|---|---|---|---|
| ![Scenario](docs/screenshots/scenario.png) | ![Personal Settings](docs/screenshots/settings.png) | ![Checkup](docs/screenshots/checkup.png) | ![Monitoring](docs/screenshots/monitoring.png) |

| Installed Utilities (`Apps`) |
|---|
| ![Apps](docs/screenshots/apps.png) |

---

## Measured Benchmark (Acer Nitro ANV15-52, Windows 11)

All numbers measured directly on this machine with identical methodology (6 s warm-up, 5 s idle window):

| Metric | Target | **RustSense v0.4.0** | RustSense v0.3.0 | RustSense v0.2.0 | RustSense v0.1.0 (`egui`) | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|---:|---:|---:|---:|
| **UI Working Set RAM** | ~35 MB | **36.35 MB** | 34.75 MB | 33.96 MB | 117.12 – 183.9 MB | 531.3 MB | 889.8 MB |
| **Service Working Set RAM** | ≤ 10 MB | **6.98 MB** | 7.00 MB | 6.99 MB | 6.90 MB | — | ~358 MB (15 bg procs) |
| **Combined Working Set** | **≤ 50 MB** | **43.33 MB** | 41.75 MB | 40.95 MB | — | — | 889.8 MB |
| **Combined Private Commit** | Tracked | **24.61 MB** (UI 22.91 / Svc 1.70) | 21.46 MB | 19.67 MB | 157.17+ MB | 585.7 MB | 729.4 MB |
| **5 s Idle CPU (UI / Svc)** | ~0% | **0.016 s / 0.000 s** | 0.000 s / 0.000 s | 0.156 s / 0.000 s | 0.031 s / 0.000 s | 0.031 s | 0.031 s |
| **UI Window Startup** | < 500 ms | **141 ms** | 231 ms | 138 ms | 197 ms | — | — |
| **Service Pipe Ready** | < 1500 ms | **778 ms** | 1,104 ms | 3,238 ms | — | — | — |
| **IPC `GetTelemetry` Avg** | Low | **18.71 ms** | 39.73 ms | — | — | — | — |
| **Threads (UI / Svc)** | Minimal | **15 / 6** | 15 / 6 | 17 / 6 | 27 / 6 | 136 | 232 |
| **Handles (UI / Svc)** | Minimal | **222 / 91** | 249 / 91 | 247 / 91 | 550 / 91 | — | — |
| **Binary Size (UI / Svc)** | Minimal | **1.12 MB / 0.96 MB** | 1.08 MB / 0.96 MB | 1.05 MB / 0.95 MB | 3.94 MB / 0.91 MB | Electron + 132 MB `app.asar` | 19 services |
| **`Cargo.lock` Crates** | Minimal | **60** | 60 | 60 | 413 | 6,447 files | — |
| **GPU Compiler DLLs** | None | **0** (D2D SW + WARP) | 0 | 0 | 4 (~320 MB mapped) | Chromium/ANGLE | — |

Stability checks on v0.4.0:
- **18 rapid tab switches:** UI stayed live at `39.00 MB` WS / `15` threads (no thread or handle leaks).
- **Service disconnect:** Killing `rustsense-service.exe` left `rustsense.exe` alive and responsive.

---

## Key Features in v0.4.0

- **Complete Native Nitro-Style Shell** — Top horizontal navigation (`Home`, `Scenario`, `Personal Settings`, `Checkup`, `Monitoring`, `Apps`) with 3 px orange active underline, plus a persistent collapsible right sidebar (`F9` or `>>`) containing `Scenario Profile`, 3×2 live `Monitoring` tiles, `Live Update` (local-only status), and dynamically detected `App Shortcut` tiles.
- **Home** — Toggleable `GPU | CPU` segmented frequency dial, compact hardware summary (`CPU/GPU Fan RPM`, `RAM`, `GPU Power`, `Battery`), independent geometric `RS` monogram with active `System Mode`, and stacked `GPU` / `CPU` / `System` thermal gauges showing real RTX 5050 temperature.
- **Scenario** — Profile selector (`Daily Use`, `Gaming`, `Quiet Occasion`, plus `+ Custom` / `Clone` / `Rename` / `Del`) with 3 internal tabs:
  - **Mode:** `Quiet`, `Balanced`, `Performance`, `Turbo` tiles + side-by-side GPU & CPU circular clock/usage/temp gauges (honestly labeled `OS Managed` via Windows power schemes).
  - **Fan Control:** `Auto` / `Max` / `Custom` / `Restore Auto`, CPU & GPU fixed-speed sliders, interactive draggable fan curve editor (`Silent` / `Balanced` / `Aggressive`, `+ Pt` / `- Pt` / `Reset` / `Apply Curve` / `Clear`, `Saved` / `Pending` / `Active` badges, live CPU temp vertical line), thermal safety floor & emergency override.
  - **Advanced Settings:** 8 DTS Audio presets, Windows power schemes, and explicit `Unsupported` feature gates (`GPU Overclocking`, `LCD Overdrive`).
- **Personal Settings** — Left category rail (`Battery & Charge`, `Screen`, `Keyboard`, `System`) with orange toggle switches and wrapped descriptions. Proprietary Acer CareCenter / unexposed firmware toggles are honestly marked rather than faked.
- **Checkup** — `Checkup All` + per-component `Check` actions with timestamps for `Battery`, `Storage` (real `GetDiskFreeSpaceExW` free/total capacity), and `RAM`, paired with `System Specifications` (discrete RTX 5050, BIOS, CPU, OS build, display, RAM) and `Capabilities & Notice` (read-only diagnostics — no destructive cleanup or fake repairs).
- **Monitoring** — Two-column live layout: left `GPU` & `CPU` panels (real temp/usage line graphs, fan RPM, core clock, GPU power); right `System` panel (system temp trend, RAM freq/usage, Ethernet & Wi-Fi Kbps). Includes `1m`/`5m`/`15m`/`1h` windows, `Pause`/`Resume`, `Clear`, `Export CSV`, and crosshair hover inspection.
- **Apps (`Installed Utilities`)** — Lists only genuinely installed local utilities (`NVIDIA App`, `Sound Settings`, `Task Manager`, `Device Manager`, `Power Options`) with working `Launch` buttons.
- **Compact Mode (`380 × 420`)** — Mini burnt-umber/orange widget with CPU/GPU temp, usage, RPM, RAM, profile, power state, and quick fan mode switching.

---

## Architecture

```
rustsense.exe (Win32 + Direct2D SW + DirectWrite + Tray + Settings)
   │
   ▼  Named Pipe IPC (\\.\pipe\rustsense_ipc_v1, PIPE_REJECT_REMOTE_CLIENTS)
rustsense-service.exe (independent daemon, 6.98 MB RAM, 6 threads)
   ├── AcerServiceBackend (127.0.0.1:46933/46753 + nvidia-smi + Win32)
   ├── NativeWindowsBackend (fallback if Acer services absent)
   └── MockBackend (--mock dev/test mode)
```

Docs: [`UI_SPEC_V4.md`](docs/UI_SPEC_V4.md) • [`UI_ARCHITECTURE_V2.md`](docs/UI_ARCHITECTURE_V2.md) • [`REVERSE_ENGINEERING_REPORT.md`](docs/REVERSE_ENGINEERING_REPORT.md) • [`COMPATIBILITY_MATRIX.md`](docs/COMPATIBILITY_MATRIX.md)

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

Keyboard shortcuts: `1`–`6` switch views, `Tab` cycles views, `F9` toggles the right sidebar.

## License

MIT © 2026 `l3tchupkt`
