# RustSense 1.0.0 — Release Notes

**Release Date:** 2026-12-23  
**Developer:** `l3tchupkt`  
**Platform:** Windows 10 / Windows 11 (x64)  
**License:** MIT  
**Repository:** https://github.com/l3tchupkt/RustSense

---

## Highlights

RustSense **1.0.0** is the first stable release of our independent, native Win32 + Direct2D + DirectWrite hardware-control utility built entirely in Rust.

- **Official RustSense Branding:** Multi-resolution `.ico` (16 px through 256 px) embedded in both `rustsense.exe` and `rustsense-service.exe`, taskbar, title bar, and system tray, plus crisp Direct2D bitmap rendering in the top navigation bar, Home central emblem, and startup splash.
- **Streamlined Navigation & Balanced Sidebar:** Top navigation is **`Home | Scenario | Personal Settings | Checkup | Monitoring`** (`1`–`5`, `Tab`, `F9` to collapse sidebar). The right sidebar holds **`Scenario Profile`**, **`Monitoring`**, and **`Live Update`**.
- **System Boot Effect & Real Windows Startup Management** (`Personal Settings → System`):
  - **BIOS / UEFI Boot Logo:** Marked **`Firmware Managed — Not Exposed`** (no undocumented firmware/EC writes).
  - **Windows Startup Integration:** Real per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registration, query, and removal with `--minimized` support and single-instance mutex (`Local\RustSense_SingleInstance_v1`).
  - **RustSense Startup Splash:** Configurable app-level splash displaying the official logo on launch (`500`–`2000 ms` or disabled).
- **Production-Only Telemetry:** `--mock` is disabled in release builds (`cfg!(debug_assertions)` only); async `nvidia-smi` polling keeps `ServiceState` responsive without blocking IPC.
- **Ultra-Lightweight Footprint:** **42.18 MB combined working set** (`35.06 MB` UI + `7.12 MB` service; `21.27 MB` combined private commit), **0** browser engines, **0** WebView2, **0** `egui`, **0** GPU shader compiler DLLs.
- **Portable Windows Release Package:** `RustSense-v1.0.0-windows-x64.zip` containing `rustsense.exe`, `rustsense-service.exe`, `README.md`, and `LICENSE` (plus `.sha256` checksum).

---

## Measured Benchmarks (Acer Nitro ANV15-52, Windows 11, 6 s warm-up, 5 s idle)

| Metric | **RustSense 1.0.0** | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|
| **UI Working Set** | **35.06 MB** | 531.3 MB | 889.8 MB |
| **Service Working Set** | **7.12 MB** | — | ~358 MB |
| **Combined Working Set** | **42.18 MB** | — | 889.8 MB |
| **Combined Private Commit** | **21.27 MB** | 585.7 MB | 729.4 MB |
| **5 s Idle CPU (UI / Svc)** | **0.031 s / 0.000 s** | 0.031 s | 0.031 s |
| **UI Startup** | **125 ms** | — | — |
| **Service Pipe Ready** | **765 ms** | — | — |
| **Threads (UI / Svc)** | **14 / 6** | 136 | 232 |
| **Handles (UI / Svc)** | **229 / 91** | — | — |
| **Single-Instance Check** | Verified (dup exits) | — | — |
| **Service Kill Resilience** | Verified (UI survives) | — | — |
