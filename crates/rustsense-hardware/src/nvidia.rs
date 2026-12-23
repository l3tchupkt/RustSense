use rustsense_core::GpuTelemetry;

use crate::command_no_window;

/// Queries live NVIDIA GPU telemetry via `nvidia-smi` without flashing a console window.
/// This works unprivileged and reports real temperature, power draw, VRAM, and clocks even
/// when Acer's `AcerSysMonitorService` reports `GPU1_TEMPERATURE = 0` during idle transitions.
pub fn query_nvidia_gpu() -> Option<GpuTelemetry> {
    let output = command_no_window("nvidia-smi")
        .args([
            "--query-gpu=name,driver_version,temperature.gpu,utilization.gpu,memory.used,memory.total,power.draw,clocks.gr,clocks.max.gr,clocks.mem",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&output.stdout);
    let first = line.lines().next()?.trim();
    if first.is_empty() {
        return None;
    }
    let parts: Vec<&str> = first.split(',').map(|s| s.trim()).collect();
    if parts.len() < 10 {
        return None;
    }
    let parse_f = |s: &str| s.parse::<f32>().ok();
    let parse_u = |s: &str| s.parse::<u32>().ok();
    let usage = parse_f(parts[3]);

    Some(GpuTelemetry {
        name: parts[0].to_string(),
        driver_version: Some(parts[1].to_string()),
        temperature_c: parse_f(parts[2]),
        usage_pct: usage,
        vram_used_mb: parse_u(parts[4]),
        vram_total_mb: parse_u(parts[5]),
        power_watts: parse_f(parts[6]),
        clock_mhz: parse_u(parts[7]),
        max_clock_mhz: parse_u(parts[8]),
        mem_clock_mhz: parse_u(parts[9]),
        is_idle: usage.unwrap_or(0.0) < 1.0,
    })
}

