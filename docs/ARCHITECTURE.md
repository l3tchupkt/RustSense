# RustSense Architecture

**Developer:** `l3tchupkt`  
**Language:** Rust (edition 2021, MSVC target on Windows 10/11)

## Crate Graph

```
rustsense/
├── Cargo.toml
├── crates/
│   ├── rustsense-core/       # Domain models, capabilities, errors, IPC protocol types, ring buffer
│   ├── rustsense-hardware/   # Hardware abstraction layer (HAL): Acer TCP adapter (46933/46753),
│   │                         #   Direct WMI probe (AcerGamingFunction), NVML/nvidia-smi GPU,
│   │                         #   native Windows sensors (CPU/RAM/Battery/Display), Mock backend
│   ├── rustsense-telemetry/  # Adaptive-rate collector, bounded history ring buffers,
│   │                         #   smoothing/stats, JSON/CSV snapshot export
│   ├── rustsense-fan/        # Fan controller, Auto/Max/Custom/Curve engine, hysteresis,
│   │                         #   thermal emergency override, safety clamping, restore-on-drop
│   ├── rustsense-power/      # Windows Power Plan manager (windows-rs / powercfg), battery health,
│   │                         #   AC/DC transition tracking, Display Power Saver (60/165 Hz)
│   ├── rustsense-profiles/   # Scenario profiles (Daily Use, Gaming, Quiet Occasion, Custom),
│   │                         #   JSON persistence under %APPDATA%\RustSense\profiles.json
│   ├── rustsense-monitor/    # System inventory (CPU/GPU/RAM/Storage/BIOS/Motherboard/Network),
│   │                         #   runtime health checkup & self-benchmark
│   ├── rustsense-service/    # Background daemon/service with Named Pipe IPC
│   │                         #   (\\.\pipe\rustsense_ipc_v1), graceful shutdown, Ctrl+C & SCM hooks
│   └── rustsense-ui/         # Native hardware-accelerated egui/eframe desktop app (dark gaming
│                             #   theme, red accent, live graphs, gauges, curves, system info)
├── config/                   # Default profile & safety configuration templates
├── docs/                     # Reverse-engineering report, architecture, compatibility matrix
├── benchmarks/               # Automated resource-usage benchmark scripts vs NitroSense
└── tests/                    # Workspace integration tests
```

## Key Design Decisions

1. **Zero Bloat, Native Rust:** No Electron, no Chromium, no WebView2, no bundled Node.js. Target idle memory is **< 35 MB** (vs **538.9 MB** for NitroSense UI / **900.2 MB** for the full Acer stack).
2. **Dual-Backend Hardware Abstraction (`HardwareBackend` trait):**
   - `AcerServiceBackend` (verified live on ANV15-52): speaks the native `ACER` + `u32 PacketID` + JSON framing to `127.0.0.1:46933` (`AcerAgentService`) and `127.0.0.1:46753` (`AcerSysMonitorService`), plus `nvidia-smi`/NVML for accurate RTX 5050 temperature/power/VRAM when SysMon reports `0 °C` idle, plus native Windows APIs for CPU/RAM/Battery/Storage/Display.
   - `DirectWindowsBackend`: pure Windows API + optional elevated `root\wmi:AcerGamingFunction` probe (no dependency on Acer services when running as admin/service).
   - `MockBackend`: deterministic simulated telemetry & hardware state for unit/integration tests and CI.
3. **Hardware Safety First:**
   - Never loads `inpoutx64.dll` or writes undocumented EC registers.
   - Fan curves enforce hysteresis, minimum safe duty cycle under load, and emergency thermal override (forces Max/Auto if CPU ≥ 92 °C or GPU ≥ 86 °C).
   - Every unsupported feature (`LCD Overdrive`, `GPU Overclocking` on RTX 5050) is explicitly flagged as unsupported via `CapabilityReport` and never presented as a fake toggle.
   - On exit, panic, or service stop, fan control safely returns to `Auto`.
4. **Adaptive Telemetry:** Uses bounded `VecDeque` ring buffers (default 300 samples = 5 minutes at 1 Hz) with configurable sampling intervals (`500 ms` active foreground, `2000 ms` minimized/idle, `5000 ms` battery saver) and zero busy-wait loops.
5. **Local IPC Security:** Named pipe `\\.\pipe\rustsense_ipc_v1` uses length-prefixed newline-delimited JSON messages, strictly restricted to the local machine (`PIPE_REJECT_REMOTE_CLIENTS` on Windows) and current user SID/DACL.

