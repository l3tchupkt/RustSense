# RustSense Compatibility Matrix

Target reference machine: **Acer Nitro ANV15-52** (`Sportage_RTH`, BIOS `V1.60`, NitroSense `5.1.392.0`).

| Subsystem | Feature | Hardware Status | Backend Mechanism | Safety Notes |
|---|---|---|---|---|
| Telemetry | CPU Temperature | Verified | `127.0.0.1:46753` (`CPU_TEMPERATURE`) | Read-only |
| Telemetry | CPU Core Frequencies | Verified | `127.0.0.1:46753` (`CPU_CORE_FREQUENCY`) | Read-only |
| Telemetry | CPU Usage | Verified | `:46753` / `GetSystemTimes` fallback | Read-only |
| Telemetry | GPU Temp / Power / VRAM / Clocks | Verified | `nvidia-smi` (unprivileged) | Read-only; avoids SysMon `0 °C` bug |
| Telemetry | System Temp (`SYS1`) | Verified | `127.0.0.1:46753` (`SYS1_TEMPERATURE`) | Read-only |
| Telemetry | Fan RPM (`CPU`, `GPU1`, `SYS1`) | Verified | `127.0.0.1:46753` | Read-only |
| Telemetry | RAM Usage & Clock | Verified | `:46753` / `GlobalMemoryStatusEx` | Read-only |
| Telemetry | Battery %, AC, Cycles, Capacity | Verified | `GetSystemPowerStatus` + `root\wmi:Battery*` | Read-only |
| Telemetry | Wi-Fi / Ethernet Throughput | Verified | `127.0.0.1:46753` | Read-only |
| Cooling | Fan Auto / Max / Custom | Supported | `127.0.0.1:46933` (`FAN_CONTROL`) | Clamped ≥30%; emergency Max @ 92°C/86°C; restores Auto on exit |
| Cooling | Custom Fan Curves | Software Engine | Hysteresis loop in `rustsense-fan` | Enforces safety floor |
| Power | Performance Profiles | OS Managed | `powercfg /setactive` | Firmware `Operation_Mode_Support=0` |
| Power | Display Power Saver (60/165 Hz) | Verified | `:46753` (`AUTO_REFRESH_RATE`) | Reversible toggle |
| Audio | DTS Audio Modes (8 presets) | Verified | `:46933` (`SOUND_MODE`) | `function: "DTS"` |
| Keyboard | Backlight 30s Timeout | Verified | `:46933` (`BACKLIGHT_30S`) | Reversible toggle |
| Keyboard | Windows Key Lock | Verified | `:46933` (`WIN_KEY`) | Reversible toggle |
| Keyboard | Sticky Keys Toggle | Verified | `:46933` (`STICKY_KEY`) | Reversible toggle |
| Keyboard | Keyboard RGB / Lightbar | Detected | `SUPPORT_KEYBOARD_INFO` | Type `1` (1-area), lightbar `2` |
| GPU | GPU Mode (Optimus / Discrete) | Detected | `dgpu_mode_capability=1` | Requires reboot in vendor flow; read-only in v0.1 |
| GPU | GPU Overclocking | Unsupported | Absent in `Nitro ANV15-52.ini` | Not exposed as a control |
| Display | LCD Overdrive | Unsupported | `LCD_Overdrive_support=0` | Not exposed as a control |
| Firmware | Custom Boot Logo | Detected | `1920,1080` | Read-only in v0.1 |
| Diagnostics | Device Checkup | Verified | `rustsense-monitor` | Battery, storage, RAM checks |

