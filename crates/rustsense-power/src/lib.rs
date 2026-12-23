use rustsense_core::{PerformanceMode, PowerPlanInfo, Result, RustSenseError};
use rustsense_hardware::command_no_window;
use serde::Deserialize;

/// Lists all Windows Power Schemes via `powercfg /list`.
pub fn list_power_plans() -> Result<Vec<PowerPlanInfo>> {
    let output = command_no_window("powercfg").arg("/list").output()?;
    if !output.status.success() {
        return Err(RustSenseError::CommandFailed {
            code: output.status.code().unwrap_or(-1),
            message: "powercfg /list failed".into(),
        });
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(parse_powercfg_list(&text))
}

pub fn parse_powercfg_list(output: &str) -> Vec<PowerPlanInfo> {
    let mut plans = Vec::new();
    for line in output.lines() {
        let Some(pos) = line.find("GUID:") else {
            continue;
        };
        let rest = line[pos + 5..].trim();
        let mut parts = rest.splitn(2, ' ');
        let guid = match parts.next() {
            Some(g) if g.len() >= 32 => g.trim().to_string(),
            _ => continue,
        };
        let tail = parts.next().unwrap_or("").trim();
        let active = tail.ends_with('*');
        let name = tail
            .trim_end_matches('*')
            .trim()
            .trim_start_matches('(')
            .trim_end_matches(')')
            .to_string();
        plans.push(PowerPlanInfo { guid, name, active });
    }
    plans
}

/// Switches the active Windows Power Scheme by GUID.
pub fn set_active_power_plan(guid: &str) -> Result<()> {
    if !guid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Err(RustSenseError::SafetyViolation(format!(
            "invalid power plan GUID: {guid}"
        )));
    }
    let output = command_no_window("powercfg")
        .args(["/setactive", guid])
        .output()?;
    if !output.status.success() {
        return Err(RustSenseError::CommandFailed {
            code: output.status.code().unwrap_or(-1),
            message: format!("powercfg /setactive {guid} failed"),
        });
    }
    Ok(())
}

/// Maps a logical `PerformanceMode` to the best matching installed Windows power plan.
pub fn select_plan_for_mode(
    plans: &[PowerPlanInfo],
    mode: PerformanceMode,
) -> Option<&PowerPlanInfo> {
    let keywords: &[&str] = match mode {
        PerformanceMode::Quiet | PerformanceMode::Eco => &["power saver", "quiet", "balanced"],
        PerformanceMode::Balanced => &["acer", "balanced"],
        PerformanceMode::Performance => &["high performance", "ultimate", "acer", "balanced"],
        PerformanceMode::Turbo => &["ultimate", "high performance", "acer"],
    };
    for kw in keywords {
        if let Some(p) = plans.iter().find(|p| p.name.to_lowercase().contains(kw)) {
            return Some(p);
        }
    }
    plans.first()
}

/// Detailed battery health metadata read once from Windows CIM (`root\wmi`).
#[derive(Debug, Clone, Default)]
pub struct BatteryHealthDetails {
    pub full_charge_capacity_mwh: Option<u32>,
    pub design_capacity_mwh: Option<u32>,
    pub cycle_count: Option<u32>,
}

#[derive(Deserialize)]
struct RawBatteryDetails {
    #[serde(rename = "Full")]
    full: Option<u32>,
    #[serde(rename = "Design")]
    design: Option<u32>,
    #[serde(rename = "Cycles")]
    cycles: Option<u32>,
}

pub fn query_battery_health() -> BatteryHealthDetails {
    let script = r#"
$f = (Get-CimInstance -Namespace root\wmi -ClassName BatteryFullChargedCapacity -ErrorAction SilentlyContinue | Select-Object -First 1).FullChargedCapacity
$d = (Get-CimInstance -Namespace root\wmi -ClassName BatteryStaticData -ErrorAction SilentlyContinue | Select-Object -First 1).DesignedCapacity
$c = (Get-CimInstance -Namespace root\wmi -ClassName BatteryCycleCount -ErrorAction SilentlyContinue | Select-Object -First 1).CycleCount
[pscustomobject]@{ Full = $f; Design = $d; Cycles = $c } | ConvertTo-Json -Compress
"#;
    let Ok(out) = command_no_window("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
    else {
        return BatteryHealthDetails::default();
    };
    if !out.status.success() {
        return BatteryHealthDetails::default();
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    match serde_json::from_str::<RawBatteryDetails>(raw.trim()) {
        Ok(parsed) => BatteryHealthDetails {
            full_charge_capacity_mwh: parsed.full,
            design_capacity_mwh: parsed.design,
            cycle_count: parsed.cycles,
        },
        Err(_) => BatteryHealthDetails::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_powercfg_output() {
        let sample = r#"
Existing Power Schemes (* Active)
-----------------------------------
Power Scheme GUID: 3417ad3e-58fb-4a9a-8ddd-c7bcb5e69493  (Acer)
Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)
Power Scheme GUID: 8e617de9-df90-44b5-8a9e-ecb2e70936fd  (Ultimate Power Plan) *
"#;
        let plans = parse_powercfg_list(sample);
        assert_eq!(plans.len(), 3);
        assert_eq!(plans[0].name, "Acer");
        assert!(plans[2].active);
        assert_eq!(
            select_plan_for_mode(&plans, PerformanceMode::Turbo)
                .unwrap()
                .name,
            "Ultimate Power Plan"
        );
    }
}
