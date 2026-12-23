# Changelog

All notable changes to RustSense are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.1.0] - 2026-12-23

### Added
- **System Boot Effect** panel inside `Personal Settings → System` cleanly separating:
  - **BIOS / UEFI Boot Logo:** Explicitly marked `Firmware Managed — Not Exposed` (no undocumented EC/firmware writes).
  - **Windows Startup Management:** Per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registration, live registration query (`is_launch_at_startup_enabled`), removal, `--minimized` support, and no admin rights required.
  - **Single-Instance Protection:** Named mutex (`Local\RustSense_SingleInstance_v1`) focuses the existing window and prevents duplicate instances.
  - **Auto-start Monitoring Service & View Restore:** User-configurable toggles preserved across upgrades.
  - **RustSense Startup Splash:** Displays the official RustSense logo during application launch (app-level `WM_TIMER`), with enable/disable toggle and configurable duration (`500 ms` / `900 ms` / `1500 ms` / `2000 ms`).
- **System Information** compact 2×2 grid inside `Personal Settings → System` (`Windows` build, `Application` version, `Startup` registration state, `Service` status).
- `AppSettings` schema `v2` migration with automatic `.v1.bak.json` backup and unit test (`settings_migrate_v1_to_v2_with_backup`).
- `docs/RELEASE_NOTES_1.1.0.md`.

### Removed
- Completely removed the `Apps` navigation tab, `Installed Utilities` page, `App Shortcut` right-sidebar card, and unused launcher code (`LocalAppShortcut`, `detect_installed_apps`, `launch_local_app`, `docs/screenshots/apps.png`).
- Top navigation is now **`Home | Scenario | Personal Settings | Checkup | Monitoring`**.
- Right sidebar is now cleanly balanced with three cards: **`Scenario Profile`**, **`Monitoring`**, and **`Live Update`**.

### Changed & Optimized
- Asynchronous non-blocking `nvidia-smi` GPU polling in `rustsense-hardware` (`acer_backend.rs`) so `ServiceState`'s mutex is never held across an external subprocess call.
- Named telemetry loop thread (`rustsense-telemetry`) and skipped dynamic invalidations while startup splash is active.
- Bumped workspace, crates, and Windows PE metadata to `1.1.0` (`1.1.0.0`).
- Reduced UI idle 5s CPU from `0.250 s` (1.0.0) to `0.031 s` (1.1.0) and combined idle working set to `42.18 MB` (UI `35.06 MB`, Service `7.12 MB`, `14` UI threads).

## [1.0.0] - 2026-12-23

### Added
- Official RustSense logo integrated natively across all surfaces:
  - Multi-resolution Windows icon (`resources/rustsense.ico`: 16, 24, 32, 48, 64, 128, 256 px) embedded into both `rustsense.exe` and `rustsense-service.exe`.
  - Window class icon, title bar, taskbar, and system tray icon loaded from embedded resource ID `1`.
  - Premultiplied BGRA Direct2D bitmaps (`logo_32.bgra`, `logo_256.bgra`) rendered in the top navigation bar, compact header, and Home central emblem with zero runtime image-decoder dependencies.
- Windows `VS_VERSION_INFO` metadata (`1.0.0.0`, `RustSense`, `l3tchupkt`, MIT License) embedded in both release executables.
- Safe configuration and profile schema migration (`v0` -> `v1`) with automatic backup copies (`settings.v0.bak.json`, `profiles.v0.bak.json`) and corrupt-file preservation.
- Live GitHub Releases API update check (`Check Now` in the right sidebar) reporting genuine results (`Up to date`, `Update available`, or connection error).
- Unit tests verifying `AppSettings` and `ProfileStore` v0-to-v1 migration with backup creation.
- `CHANGELOG.md` and `docs/RELEASE_NOTES_1.0.0.md`.

### Changed
- Bumped workspace and all 9 crates to `1.0.0`.
- Replaced developer-oriented status bar string with clean user-facing `Connected • Hardware monitoring active` / `Disconnected — click to retry`.
- Improved `Checkup` honesty: Battery reports `Present` when design capacity is not exposed by firmware (instead of assuming `Good`), Storage distinguishes `Capacity OK` / `SMART unavailable` from verified `Healthy` status, and RAM reports `OK` only when live data is present.
- Empty `Monitoring` graphs now display `Waiting for telemetry samples...` instead of a flat line.
- Executable paths on `Apps` (`Installed Utilities`) are verified immediately before launching via `ShellExecuteW`.
- Home central emblem scales cleanly up to `256 px` at 1080p/high-DPI.

### Security & Production Hardening
- Gated `--mock` strictly behind `cfg!(debug_assertions)` in both `rustsense.exe` and `rustsense-service.exe`; release binaries ignore `--mock` and cannot fall back to simulated telemetry.
- Removed dead v0.1.0 `egui` leftover files (`crates/rustsense-ui/src/{app.rs,theme.rs,worker.rs}`).

## [0.4.0] - 2026-12-23
- Complete native Win32 + Direct2D + DirectWrite UI reconstruction with top horizontal navigation (`Home`, `Scenario`, `Personal Settings`, `Checkup`, `Monitoring`, `Apps`) and persistent collapsible right sidebar (`F9`).
- Added `Checkup` page (`Battery`, `Storage` via `GetDiskFreeSpaceExW`, `RAM`), `Apps` local utility launcher, and wrapped `Personal Settings` category layout.

## [0.3.0] - 2026-12-23
- Compact `TelemetryPoint` ring buffer (3,600 samples / 1 hour), `SamplingMode` scheduler, interactive fan curve editor (`+ Pt`/`- Pt`/`Reset`/`Apply`/`Clear`, presets, live temperature line), Monitoring time windows (`1m`/`5m`/`15m`/`1h`), CSV export, hover tooltips, and `380×420` compact mode.

## [0.2.0] - 2026-12-23
- Replaced `egui`/`eframe`/`glow` with native Win32 + Direct2D software rendering + DirectWrite, reducing idle UI RAM from 117–184 MB to ~34 MB and eliminating GPU shader compiler DLLs.

## [0.1.0] - 2026-12-23
- Phase 1 reverse engineering of Acer NitroSense on Nitro ANV15-52 (`docs/REVERSE_ENGINEERING_REPORT.md`).
- Initial 9-crate Rust workspace, local Named Pipe IPC service, safety-bounded fan controller, and profile store.

