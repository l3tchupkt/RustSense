# RustSense v0.2.0 — Native Win32 UI Architecture & Migration Plan

**Author:** `l3tchupkt`  
**Date:** 2026-12-23  
**Goal:** Replace `egui`/`eframe`/`glow` (OpenGL) with a pure native Windows **Win32 + Direct2D (Software/CPU) + DirectWrite** UI while strictly decoupling UI from hardware via Named Pipe IPC.

---

## 1. Measured v0.1.0 Baseline (Nitro ANV15-52)

| Metric | `rustsense-service` v0.1.0 | `rustsense.exe` v0.1.0 (`egui`) | NitroSense UI (4 procs) | Full Acer Stack (19 procs) |
|---|---:|---:|---:|---:|
| Binary Size | 0.91 MB | 3.94 MB | Electron + 132 MB `app.asar` | 19 services |
| Working Set RAM | **6.90 MB** | **117.12 – 183.9 MB** | 531.3 MB | 889.8 MB |
| Private Commit | **1.45 MB** | **157.17 – 217.0 MB** | 585.7 MB | 729.4 MB |
| 5 s Idle CPU Delta | **0.000 – 0.016 s** | **0.000 – 0.031 s** | 0.031 s | 0.031 s |
| Thread Count | **6** | **27** | 136 | 232 |
| Handle Count | **91** | **550** | — | — |
| Startup to Ready | **3,238 ms** (blocking CIM) | **197 ms** | — | — |
| `Cargo.lock` Crates | — | **413** | — | — |

### Root Causes Identified in v0.1.0
1. **GPU Shader Compiler Overhead in UI Process:** `eframe` + `glow` loaded NVIDIA/Intel OpenGL & D3D drivers directly into `rustsense.exe`:
   - `nvgpucomp64.dll` (105.66 MB), `nvwgf2umx.dll` (86.10 MB), `igc64.dll` (81.65 MB), `nvoglv64.dll` (46.67 MB), `igd10um64xe.DLL` (17.07 MB), `nvppex.dll` (7.15 MB), `igdgmm64.dll` (5.66 MB).
   - Opening an OpenGL context also risks waking the RTX 5050 dGPU on battery.
2. **UI Embedded Hardware Backend Directly:** `rustsense-ui` did not use `rustsense-service` IPC (`\\.\pipe\rustsense_ipc_v1`).
3. **Slow Service Startup (3,238 ms):** `ServiceState::new_live()` ran PowerShell CIM discovery (`collect_system_info` + `query_battery_health`) synchronously before creating the Named Pipe.
4. **Heavy Visual Framework:** `egui`/`eframe`/`egui_plot`/`winit`/`image`/`accesskit` accounted for ~350 transitive crates in `Cargo.lock`.

---

## 2. v0.2.0 Target Architecture

```
rustsense.exe (Win32 HWND + Direct2D SW + DirectWrite + Tray + Settings)
      │
      ▼  (pure UI — zero hardware/WMI/OpenGL calls)
  AppState  (cached SystemInfo, Capabilities, bounded telemetry ring, dirty flags)
      │
      ▼  (single background IPC worker thread; pauses on minimize-to-tray)
  IpcClient (\\.\pipe\rustsense_ipc_v1 — strongly typed JSON, retry + reconnect)
      │
      ▼
rustsense-service.exe (independent Windows process, < 10 MB RAM, < 50 ms pipe-ready)
      │
      ├── AcerServiceBackend (127.0.0.1:46933/46753 + nvidia-smi + Win32)
      ├── NativeWindowsBackend (fallback if Acer services absent)
      └── MockBackend (--mock dev/test mode)
```

### Key Rendering Decision: Direct2D Software Rasterizer
Using `ID2D1HwndRenderTarget` with `D2D1_RENDER_TARGET_TYPE_SOFTWARE` (or `ID2D1DCRenderTarget` + GDI fallback) plus `IDWriteFactory` (`Segoe UI` ClearType text):
- Zero OpenGL, Vulkan, or D3D shader compiler DLLs loaded.
- Does **not** wake the RTX 5050 dGPU on battery.
- Crisp vector hairlines, flat industrial surfaces, exact tabular readouts, and fast polyline graphs.
- Repaints **only** on user input, resize, or dirty telemetry `InvalidateRect` — **0% idle CPU** with no continuous render loop.
- Per-Monitor V2 DPI awareness (`SetProcessDpiAwarenessContext`) + `WM_DPICHANGED` handling.
- Native dark title bar via `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE)`.

---

## 3. Dependency Changes

- **Removed from workspace:** `eframe`, `egui`, `egui_plot` (eliminates `winit`, `glutin`, `glow`, `image`, `ab_glyph`, `accesskit`, `arboard`, `moxcms`, `png`, ~350 crates).
- **Added (official Microsoft `windows-rs`):** `windows` crate with minimal features strictly for `Win32_Graphics_Direct2D`, `Win32_Graphics_DirectWrite`, `Win32_Graphics_Dwm`, `Win32_Graphics_Gdi`, `Win32_UI_WindowsAndMessaging`, `Win32_UI_Shell`, `Win32_UI_HiDpi`, `Win32_System_Com`, `Win32_System_LibraryLoader`, `Win32_System_Registry`, `Win32_Foundation`.
- **Preserved untouched:** `rustsense-hardware`, `rustsense-telemetry`, `rustsense-fan`, `rustsense-power`, `rustsense-profiles`, `rustsense-monitor`.

---

## 4. Layout & Navigation (1050 × 680 default, 420 × 540 compact mode)

Sidebar (`176 px` fixed, `#16191F`) + Main Pane (`#111317`) + Status Bar (`24 px`).
Sharp 1px hairline borders (`#282E3A`), 2–4 px corner radius, subtle nitro-red accent (`#D93829`), zero decorative gradients or oversized cards.

1. **Home** — Compact numeric readouts: CPU (temp, load, clock, fan RPM), GPU (temp, load, clock, VRAM, power, fan RPM), RAM (used/total/%), Battery (%, AC, health, cycles), quick Scenario bar. Shows `N/A` for unavailable sensors.
2. **Scenario** — Daily Use, Gaming, Quiet, + custom profile create/apply/delete. Shows mapped OS power plan, fan mode, DTS audio, Display Power Saver, Win Key, Backlight 30s with real apply status feedback.
3. **Fan Control** — Live CPU/GPU RPM, `Auto` / `Max` / `Custom` / `Restore Auto`, precision duty-cycle sliders (30–100% safety-clamped), curve presets (`Silent`, `Balanced`, `Aggressive`), editable threshold/speed points with compact Direct2D curve plot, emergency override indicator (`92 °C` CPU / `86 °C` GPU).
4. **Monitoring** — Lightweight Direct2D line charts with bounded 300-sample buffer, toggleable metric series (CPU/GPU/Sys Temp, CPU/GPU/RAM %, CPU/GPU RPM, CPU/GPU Clock), CSV export, dirty-rect updates only.
5. **Personal Settings** — Launch at startup (`HKCU\...\Run`), Minimize to tray, Start minimized, Temperature unit (`°C`/`°F`), Sampling interval, Compact mode, Theme accent (`Crimson`/`Amber`/`Slate`), Log level, plus verified device toggles (DTS Audio, Backlight 30s, Win Key Lock, Sticky Keys, Display Power Saver). Persisted to `%APPDATA%\RustSense\settings.json`.
6. **System Information** — Dense hardware table (Model, Motherboard, BIOS, OS, CPU, GPUs, RAM, Storage, Display, Power Plan), one-click Device Checkup, and honest Capability Matrix (`Verified` / `Supported` / `OS Managed` / `Unsupported`).

---

## 5. Migration Steps

1. Extend `rustsense-core` (`ipc.rs`, `types.rs`) with `GetProfiles`, `UpsertProfile`, `DeleteProfile`, `GetFanCurve`, `SetFanCurve`, `RunCheckup`, and `AppSettings`.
2. Upgrade `rustsense-service` to open `\\.\pipe\rustsense_ipc_v1` **immediately** (< 50 ms) and hydrate slow CIM `SystemInfo` / `BatteryHealth` asynchronously on a one-shot init thread; keep `--mock` support intact.
3. Rewrite `rustsense-ui` using pure Win32 + Direct2D (`D2D1_RENDER_TARGET_TYPE_SOFTWARE`) + DirectWrite + `Shell_NotifyIconW` tray + `IpcClient` (zero `egui`, zero OpenGL, zero direct hardware access).
4. Remove `eframe`, `egui`, `egui_plot` from root `Cargo.toml` and bump workspace version to `0.2.0`.
5. Build, test, verify live IPC/service disconnect/reconnect/resize/DPI/tray lifecycle, run repeatable benchmark comparing v0.2.0 vs v0.1.0 vs NitroSense, and update docs & `README.md`.

