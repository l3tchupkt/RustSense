# RustSense 1.0.0

**Independent, ultra-lightweight native Win32 + Direct2D + DirectWrite hardware-control utility for Windows 10/11.**  
Developed by [`l3tchupkt`](https://github.com/l3tchupkt/RustSense) • MIT License.

> **Disclaimer:** RustSense is an independent clean-room utility and is **not** affiliated with Acer Inc. It never modifies BIOS, EC firmware, or installed OEM software, and never loads raw port I/O drivers (`inpoutx64.dll`).

---

## Screenshots

![RustSense 1.0.0 Home](docs/screenshots/home.png)

| Scenario | Personal Settings (`System Boot Effect`) | Checkup | Monitoring |
|---|---|---|---|
| ![Scenario](docs/screenshots/scenario.png) | ![System Boot Effect](docs/screenshots/settings_system.png) | ![Checkup](docs/screenshots/checkup.png) | ![Monitoring](docs/screenshots/monitoring.png) |

| Startup Splash (Official Logo) | Sidebar Collapsed (`F9`) |
|---|---|
| ![Startup Splash](docs/screenshots/splash.png) | ![Home Collapsed](docs/screenshots/home_collapsed.png) |

---

## Features

- **Home** — Official RustSense emblem, toggleable `GPU | CPU` segmented frequency dial, compact hardware summary (`CPU/GPU Fan RPM`, `RAM`, `GPU Power`, `Battery`), active `System Mode`, and stacked `GPU` / `CPU` / `System` thermal gauges.
- **Scenario** — Profile manager (`Daily Use`, `Gaming`, `Quiet Occasion`, plus `+ Custom` / `Clone` / `Rename` / `Del`) with `Mode` (`Quiet`, `Balanced`, `Performance`, `Turbo` — OS Managed via Windows power schemes), interactive `Fan Control` curve editor (30% safety floor, `92°C` CPU / `86°C` GPU emergency override), and `Advanced Settings` (8 DTS Audio presets, power plans, explicit `Unsupported` feature gates).
- **Personal Settings** — Category rail (`Battery & Charge`, `Screen`, `Keyboard`, `System`):
  - **System Information:** Windows build, application version (`1.0.0`), actual `HKCU\...\Run` startup registration state, and service status.
  - **System Boot Effect:** Clear separation between BIOS/UEFI boot logo (**`Firmware Managed — Not Exposed`**), Windows per-user startup (`Start with Windows`, `Start minimized`, `Auto-start monitoring service`, `Restore previous view on launch`), and app-level **RustSense startup splash** (`500`–`2000 ms` or disabled).
  - Single-instance protection prevents duplicate windows.
- **Checkup** — `Checkup All` and per-component checks with timestamps for `Battery`, `Storage` (`GetDiskFreeSpaceExW` capacity + CIM `Get-PhysicalDisk` health), and `RAM`, plus `System Specifications` and read-only diagnostic notices.
- **Monitoring** — Live `GPU` and `CPU` panels (temperature/utilization graphs, fan RPM, core clock, GPU power) plus `System` panel (temperature trend, RAM freq/usage, Ethernet & Wi-Fi Kbps). Supports `1m`/`5m`/`15m`/`1h` windows, `Pause`/`Resume`, `Clear`, `Export CSV`, and hover inspection.
- **Right Sidebar (collapsible via `F9`)** — Three balanced cards: `Scenario Profile`, 3×2 live `Monitoring` tiles, and real GitHub Releases `Live Update` checker.
- **Compact Mode (`380 × 420`)** — Minimal floating hardware readout with quick fan mode buttons.

---

## Download & Installation

Download **`RustSense-v1.0.0-windows-x64.zip`** from the [GitHub Releases](https://github.com/l3tchupkt/RustSense/releases) page, extract it to a folder (e.g. `C:\Program Files\RustSense\`), and run **`rustsense.exe`**. Keep `rustsense-service.exe` in the same folder.

Keyboard shortcuts: `1`–`5` switch views, `Tab` cycles views, `F9` toggles the right sidebar.

---

## Measured Benchmarks (Acer Nitro ANV15-52, Windows 11, 6 s warm-up, 5 s idle)

| Metric | **RustSense 1.0.0** | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|
| **UI Working Set RAM** | **35.06 MB** | 531.3 MB | 889.8 MB |
| **Service Working Set RAM** | **7.12 MB** | — | ~358 MB (15 bg procs) |
| **Combined Working Set** | **42.18 MB** | — | 889.8 MB |
| **Combined Private Commit** | **21.27 MB** | 585.7 MB | 729.4 MB |
| **5 s Idle CPU (UI / Svc)** | **0.031 s / 0.000 s** | 0.031 s | 0.031 s |
| **UI Window Startup** | **125 ms** | — | — |
| **Service Pipe Ready** | **765 ms** | — | — |
| **Threads (UI / Svc)** | **14 / 6** | 136 | 232 |
| **Handles (UI / Svc)** | **229 / 91** | — | — |
| **Binary Size (UI / Svc)** | **1.49 MB / 1.06 MB** | Electron + 132 MB `app.asar` | 19 services |

---

## Build from Source

Requires Rust stable (MSVC toolchain) and Windows 10/11 SDK (`rc.exe` for icon/version embedding).

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release --workspace
```

---

## Documentation

- [`CHANGELOG.md`](CHANGELOG.md)
- [`docs/RELEASE_NOTES_1.0.0.md`](docs/RELEASE_NOTES_1.0.0.md)
- [`docs/UI_SPEC_V4.md`](docs/UI_SPEC_V4.md)
- [`docs/REVERSE_ENGINEERING_REPORT.md`](docs/REVERSE_ENGINEERING_REPORT.md)
- [`docs/COMPATIBILITY_MATRIX.md`](docs/COMPATIBILITY_MATRIX.md)

## License

MIT © 2026 `l3tchupkt`
