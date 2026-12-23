# RustSense v0.4.0 — Native Nitro-Style UI Layout Specification

**Author:** `l3tchupkt`  
**References:** User-supplied NitroSense screenshots (Home, Scenario, Personal Settings, Checkup, Monitoring)  
**Target:** Windows 10/11 • Native Win32 + Direct2D (Software/CPU) + DirectWrite  
**Branding:** Independent RustSense identity (`RS` mark, no Acer logos/trademarks)

---

## 1. Visual System

| Token | Hex | Usage |
|---|---|---|
| `BG_CANVAS` | `#0E0604` | Primary window canvas (near-black, subtle warm brown tint) |
| `BG_NAV` | `#090504` | Top horizontal navigation bar (`44 px`) |
| `BG_PANEL` | `#120A07` | Main content panels |
| `BG_PANEL_ALT` | `#1B0C06` | Sub-panels, active control tiles, dial tracks |
| `BG_SIDEBAR` | `#2B1208` | Persistent right sidebar (`248 px`, collapsible) |
| `BG_SIDEBAR_CARD` | `#190904` | Cards inside right sidebar |
| `BORDER` | `#4E2411` | Subtle 1px dark-orange/brown hairline border |
| `BORDER_ACCENT` | `#8F3D19` | Highlighted borders & corner ticks |
| `ORANGE` | `#E8631A` | Primary Nitro-inspired accent (active underline, Mode fill, toggles, CPU/GPU bars) |
| `AMBER` | `#E59224` | Utilization curve, warm dial start, `OS Managed` badges |
| `CRIMSON` | `#E02826` | High temp readings, thermal arc end, errors |
| `GREEN` | `#22C55E` | `Verified` / `Good` health status |
| `TEXT_PRIMARY` | `#F2EDE9` | Warm off-white primary text |
| `TEXT_SECONDARY` | `#A8958A` | Labels, descriptions |
| `TEXT_MUTED` | `#746057` | Timestamps, axis labels, subtle dividers |

---

## 2. Global Shell (`1180 × 700` default, resizable down to `980 × 600`, Compact `380 × 420`)

```
┌────────────────────────────────────────────────────────────────────────────┐
│ [RS]  Home  Scenario  Personal Settings  Checkup  Monitoring  Apps   [i][⇥]│ 44 px
├──────────────────────────────────────────────────────────┬─────────────────┤
│                                                          │ Scenario Profile│
│                                                          │  [Active v]     │
│                  Active Page Viewport                    │  Mode / Fan     │
│                                                          ├─────────────────┤
│                                                          │ Monitoring (3×2)│
│                                                          │  GPU% GPU° CPU% │
│                                                          │  CPU° SYS° RAM% │
│                                                          ├─────────────────┤
│                                                          │ Live Update     │
│                                                          ├─────────────────┤
│                                                          │ App Shortcuts   │
├──────────────────────────────────────────────────────────┴─────────────────┤
│ Status message                                    Live • acer-sysmon+nvml  │ 22 px
└────────────────────────────────────────────────────────────────────────────┘
```

- Right sidebar (`248 px`) is **collapsible** via `[⇥]` button in the top bar (or `F9`).
- Active top-nav tab gets a crisp **3 px `#E8631A` underline**.
- All pages share identical spacing, panel corner brackets (drawn cleanly via 4 hairline `DrawLine` ticks in Direct2D!), and typography (`Segoe UI` via DirectWrite).

---

## 3. Page-by-Page Mapping

1. **Home:** Left `GPU | CPU` toggleable frequency dial + compact Hardware Summary; Center `RS` geometric emblem + active `System Mode`; Right `TEMPERATURE` stack (`GPU °C`, `CPU °C`, `System °C` segmented circular gauges — using **real RTX 5050 temperature**, never `0 °C`). Clicking dials/temps navigates to Monitoring/Scenario.
2. **Scenario:** Profile dropdown/selector (`Daily Use`, `Gaming`, `Quiet Occasion`, custom) + `Create`/`Clone`/`Rename`/`Del` + 3 internal tabs (`Mode`, `Fan Control`, `Advanced Settings`):
   - `Mode`: `Quiet`, `Balanced`, `Performance`, `Turbo` selectable tiles + side-by-side **GPU** and **CPU** circular gauges (`Core Clock`, `Usage`, `Temp`, model name).
   - `Fan Control`: Full v0.3.0 interactive fan curve editor (`Auto`/`Max`/`Custom`, sliders, draggable points, `+ Pt`/`- Pt`/`Reset`/`Apply`/`Clear`, `Silent`/`Balanced`/`Aggressive`, live temp line, `Saved`/`Pending`/`Active`).
   - `Advanced Settings`: Verified device toggles & explicit `Unsupported` readouts (`GPU OC`, `LCD Overdrive`).
3. **Personal Settings:** Left category rail (`Battery & Charge`, `Screen`, `Keyboard`, `System`) + right grouped settings panels with compact orange toggle switches and 1-line descriptions.
4. **Checkup:** Top `Checkup All` action + `System Info ›` link; Left health stack (`Battery`, `Storage` with real `GetDiskFreeSpaceExW` free space, `RAM`) with individual `Check` buttons and `Last checked` timestamps; Right `System Specs` & `Capabilities` & honest diagnostic note.
5. **Monitoring:** Exact Reference A 2-column grid — Left: `GPU` panel (top) + `CPU` panel (bottom) with big red `°C` / amber `%`, thin temp+usage chart, bottom RPM & MHz. Right: `System` panel with `System Temp °C` + trend chart, `RAM Freq / Usage`, `Ethernet Down/Up`, `Wi-Fi Down/Up`, plus `1m/5m/15m/1h`, `Pause`, `Clear`, `Export CSV`, and crosshair hover tooltip.
6. **Apps:** Dynamically detected locally installed hardware/system utilities only (no fake Acer integrations).

