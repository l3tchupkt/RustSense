# RustSense 1.1.0 — Release Notes

**Release Date:** 2026-12-23  
**Developer:** `l3tchupkt`  
**Platform:** Windows 10 / Windows 11 (x64)  
**License:** MIT  
**Repository:** https://github.com/l3tchupkt/rustsense

---

## What's New in 1.1.0

1. **Streamlined Navigation & Balanced Sidebar (`Apps` Removed)**
   - Removed the `Apps` tab, `Installed Utilities` view, `App Shortcut` sidebar card, and all unused launcher code.
   - Top navigation is now **`Home | Scenario | Personal Settings | Checkup | Monitoring`** (`1`–`5`, `Tab` cycles, `F9` toggles sidebar).
   - Right sidebar is rebalanced around three compact cards: **`Scenario Profile`**, **`Monitoring`**, and **`Live Update`**.

2. **System Boot Effect & Real Windows Startup Management** (`Personal Settings → System`)
   - Clearly distinguishes three separate layers:
     - **BIOS / UEFI Boot Logo:** Marked **`Firmware Managed — Not Exposed`** (Windows provides no universal safe API to replace OEM firmware logos; RustSense never performs undocumented firmware/EC writes).
     - **Windows Startup Integration:** Real per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registration, query, and removal with `--minimized` support and single-instance mutex (`Local\RustSense_SingleInstance_v1`).
     - **RustSense Startup Splash:** App-level splash displaying the official RustSense logo on launch, configurable duration (`500`–`2000 ms`) or fully disabled.
   - Added toggles for `Auto-start monitoring service` and `Restore previous view on launch`.
   - Added compact **System Information** readout (`Windows`, `Application`, `Startup`, `Service`).

3. **Performance & Service Lock Optimization**
   - Moved `nvidia-smi` polling off the `ServiceState` mutex onto a throttled one-shot background thread (`rustsense-gpu`) so IPC reads never stall behind an external subprocess.
   - Config schema upgraded safely from `v1` → `v2` with automatic `.v1.bak.json` backup.

---

## Measured Benchmarks (Acer Nitro ANV15-52, Windows 11, 6 s warm-up, 5 s idle)

| Metric | **RustSense 1.1.0** | RustSense 1.0.0 | NitroSense UI (4 procs) |
|---|---:|---:|---:|
| **UI Working Set** | **35.06 MB** | 40.59 MB | 531.3 MB |
| **Service Working Set** | **7.12 MB** | 7.03 MB | — |
| **Combined Working Set** | **42.18 MB** | 47.63 MB | 889.8 MB (19 procs) |
| **Combined Private Commit** | **21.27 MB** | 24.16 MB | 585.7 MB |
| **5 s Idle CPU (UI / Svc)** | **0.031 s / 0.000 s** | 0.250 s / 0.000 s | 0.031 s |
| **UI Startup** | **125 ms** | 142 ms | — |
| **Service Pipe Ready** | **765 ms** | 782 ms | — |
| **IPC `GetTelemetry` Avg** | **38.19 ms** | 15.83 ms | — |
| **Threads (UI / Svc)** | **14 / 6** | 17 / 6 | 136 |
| **Single-Instance Check** | Verified (dup exits) | — | — |
| **15 Tab Switches Stability** | 38.24 MB / 14 threads | — | — |
| **Service Kill Resilience** | Verified (UI survives) | Verified | — |

---

## Upgrade Notes

Existing `1.0.0` installations upgrade automatically: `settings.json` migrates from `v1` to `v2` while preserving all preferences and saving `settings.v1.bak.json` in `%APPDATA%\RustSense\`.
