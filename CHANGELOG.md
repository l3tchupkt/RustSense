# Changelog

All notable changes to RustSense are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2026-12-23

### Added
- Official RustSense logo integrated natively across all surfaces:
  - Multi-resolution Windows icon (`resources/rustsense.ico`: 16, 24, 32, 48, 64, 128, 256 px) embedded into both `rustsense.exe` and `rustsense-service.exe`.
  - Window class icon, title bar, taskbar, and system tray icon loaded from embedded resource ID `1`.
  - Premultiplied BGRA Direct2D bitmaps (`logo_32.bgra`, `logo_256.bgra`) rendered in the top navigation bar, compact header, Home central emblem, and startup splash with zero runtime image-decoder dependencies.
- Windows `VS_VERSION_INFO` metadata (`1.0.0.0`, `RustSense`, `l3tchupkt`, MIT License) embedded in both release executables.
- **System Boot Effect** panel inside `Personal Settings → System` cleanly separating:
  - **BIOS / UEFI Boot Logo:** Explicitly marked `Firmware Managed — Not Exposed` (no undocumented EC/firmware writes).
  - **Windows Startup Management:** Per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registration, live query (`is_launch_at_startup_enabled`), removal, `--minimized` support, and no admin rights required.
  - **Single-Instance Protection:** Named mutex (`Local\RustSense_SingleInstance_v1`) focuses the existing window instead of spawning duplicates.
  - **Auto-start Monitoring Service & View Restore:** User-configurable toggles preserved across upgrades.
  - **RustSense Startup Splash:** Displays the official RustSense logo during application launch (app-level `WM_TIMER`), with enable/disable toggle and configurable duration (`500` / `900` / `1500` / `2000 ms`).
- **System Information** compact 2×2 grid inside `Personal Settings → System` (`Windows` build, `Application` version, `Startup` registration state, `Service` status).
- Safe configuration and profile schema migration (`v0` -> `v1` -> `v2`) with automatic backup copies and corrupt-file preservation, covered by unit tests.
- Live GitHub Releases API update check (`Check Now` in the right sidebar) reporting genuine results.
- Automated GitHub Actions Release workflow (`.github/workflows/release.yml`) packaging `RustSense-v1.0.0-windows-x64.zip` + SHA-256 checksum.

### Changed & Optimized
- Streamlined top navigation to **`Home | Scenario | Personal Settings | Checkup | Monitoring`** and balanced the collapsible right sidebar (`F9`) with three cards: **`Scenario Profile`**, **`Monitoring`**, and **`Live Update`**.
- Asynchronous non-blocking `nvidia-smi` GPU polling in `rustsense-hardware` (`acer_backend.rs`) so `ServiceState`'s mutex is never held across an external subprocess call.
- Clean user-facing status bar (`Connected • Hardware monitoring active` / `Disconnected — click to retry`).
- Honest `Checkup` diagnostics (`Present` when battery design capacity is unavailable, `Capacity OK` / `SMART unavailable` when SMART is absent, `OK` for RAM only when live data exists).
- Empty `Monitoring` graphs display `Waiting for telemetry samples...` instead of a flat line.
- Idle benchmarks: **42.18 MB combined working set** (UI `35.06 MB`, Service `7.12 MB`), `0.031 s` UI 5s CPU, `0.000 s` Service 5s CPU, `14` UI threads, `125 ms` window startup.

### Security & Cleanup
- Gated `--mock` strictly behind `cfg!(debug_assertions)` in both `rustsense.exe` and `rustsense-service.exe`; release binaries ignore `--mock` and cannot fall back to simulated telemetry.
- Removed dead v0.1.0 `egui` leftover files (`crates/rustsense-ui/src/{app.rs,theme.rs,worker.rs}`) and removed the `Apps` / `App Shortcut` section and launcher code.

## [0.4.0] - 2026-12-23
- Complete native Win32 + Direct2D + DirectWrite UI reconstruction with top horizontal navigation and persistent collapsible right sidebar (`F9`).

## [0.3.0] - 2026-12-23
- Compact `TelemetryPoint` ring buffer (3,600 samples / 1 hour), `SamplingMode` scheduler, interactive fan curve editor, Monitoring time windows (`1m`/`5m`/`15m`/`1h`), CSV export, hover tooltips, and `380×420` compact mode.

## [0.2.0] - 2026-12-23
- Replaced `egui`/`eframe`/`glow` with native Win32 + Direct2D software rendering + DirectWrite, reducing idle UI RAM from 117–184 MB to ~34 MB and eliminating GPU shader compiler DLLs.

## [0.1.0] - 2026-12-23
- Phase 1 reverse engineering of Acer NitroSense on Nitro ANV15-52 (`docs/REVERSE_ENGINEERING_REPORT.md`).
- Initial 9-crate Rust workspace, local Named Pipe IPC service, safety-bounded fan controller, and profile store.
