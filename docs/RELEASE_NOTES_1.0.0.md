# RustSense 1.0.0 — Release Notes

**Release Date:** 2026-12-23  
**Developer:** `l3tchupkt`  
**Platform:** Windows 10 / Windows 11 (x64)  
**License:** MIT  
**Repository:** https://github.com/l3tchupkt/rustsense

---

## Highlights

RustSense **1.0.0** is the first stable production release of our independent, native Win32 + Direct2D + DirectWrite hardware-control utility built entirely in Rust.

- **Official RustSense Branding:** Multi-resolution `.ico` (16 px through 256 px) embedded in both `rustsense.exe` and `rustsense-service.exe`, taskbar, title bar, and system tray, plus high-resolution Direct2D bitmap rendering in the top navigation bar and Home central emblem.
- **Ultra-Lightweight Footprint:** Runs in **~47.6 MB combined working set** (`40.6 MB` UI at 1080p + `7.0 MB` background service; `24.2 MB` combined private commit) with **0** browser engines, **0** WebView2, **0** `egui`, and **0** GPU shader compiler DLLs.
- **Production-Only Telemetry:** `--mock` is disabled in release builds (`cfg!(debug_assertions)` only). Release binaries cannot accidentally display simulated telemetry or capabilities.
- **Safe Upgrade Migration:** Existing v0.4.0 `settings.json` and `profiles.json` files migrate cleanly to schema `v1` with automatic `.v0.bak.json` backups preserved before writing.
- **Honest Diagnostics & Status:** Clean status bar (`Connected • Hardware monitoring active`), real GitHub Releases update check, explicit `Unavailable`/`Present`/`Capacity OK` states when firmware does not expose optional metrics, and verified executable path checks before launching local utilities.

---

## Release Artifacts

- `rustsense.exe` (`1.49 MB`, GUI subsystem, no console window, embedded icon + `1.0.0.0` PE metadata)
- `rustsense-service.exe` (`1.06 MB`, background hardware daemon, embedded icon + `1.0.0.0` PE metadata)

---

## Verified Hardware & Limitations (Acer Nitro ANV15-52, BIOS V1.60)

| Feature | Status | Notes |
|---|---|---|
| CPU & System temperature | Verified | Live via local Acer monitoring service |
| NVIDIA RTX 5050 temperature, clock, usage, power | Verified | Live via `nvidia-smi`/NVML (avoids SysMon `0°C` bug) |
| CPU / GPU fan RPM telemetry | Verified | Live RPM readouts |
| RAM usage & network throughput | Verified | Live Win32/SysMon counters |
| Performance modes (`Quiet`/`Balanced`/`Performance`/`Turbo`) | OS Managed | Applied via Windows power schemes (`powercfg`) |
| Fan control (`Auto`/`Max`/`Custom`/curves) | Supported | Safety floor 30%, emergency override `92°C` CPU / `86°C` GPU |
| DTS Audio modes (8 presets) | Supported | Via local Acer service |
| Display Power Saver, Sticky Keys, Win Key Lock, Backlight 30s | Supported | Via Win32 / local service |
| Storage capacity & physical disk health | Verified | `GetDiskFreeSpaceExW` + CIM `Get-PhysicalDisk` |
| Battery charge, AC state, cycle count, full charge capacity | Verified | Design capacity not exposed by firmware on ANV15-52 |
| Optimized Battery Charging (80% cap) | Firmware Managed | Controlled by Acer CareCenter encrypted channel; informational only |
| GPU Overclocking | Unsupported | RTX 5050 (`DEV_2D98`) absent from vendor OC table |
| LCD Overdrive | Unsupported | Disabled (`0`) in ANV15-52 firmware |

---

## Measured Benchmarks (1080p, 6 s warm-up, 5 s idle window)

| Metric | RustSense 1.0.0 | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|
| UI Working Set | **40.59 MB** | 531.3 MB | 889.8 MB |
| Service Working Set | **7.03 MB** | — | ~358 MB |
| Combined Working Set | **47.63 MB** | — | 889.8 MB |
| Combined Private Commit | **24.16 MB** | 585.7 MB | 729.4 MB |
| IPC `GetTelemetry` avg | **15.83 ms** | — | — |
| UI Startup | **142 ms** | — | — |
| Service Pipe Ready | **782 ms** | — | — |
| Threads (UI / Service) | **17 / 6** | 136 | 232 |

