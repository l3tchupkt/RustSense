use rustsense_core::{
    CustomFanTarget, FanControlState, FanCurve, FanCurvePoint, FanMode, Result, RustSenseError,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanSafetyConfig {
    pub min_custom_percent: u8,
    pub max_custom_percent: u8,
    pub cpu_emergency_temp_c: f32,
    pub gpu_emergency_temp_c: f32,
    pub hysteresis_c: f32,
    pub restore_auto_on_exit: bool,
}

impl Default for FanSafetyConfig {
    fn default() -> Self {
        Self {
            min_custom_percent: 30,
            max_custom_percent: 100,
            cpu_emergency_temp_c: 92.0,
            gpu_emergency_temp_c: 86.0,
            hysteresis_c: 3.0,
            restore_auto_on_exit: true,
        }
    }
}

/// Evaluates a piecewise-linear fan curve for a given temperature.
pub fn evaluate_curve(curve: &FanCurve, temp_c: f32) -> u8 {
    if curve.points.is_empty() {
        return 50;
    }
    let mut pts = curve.points.clone();
    pts.sort_by(|a, b| a.temp_c.total_cmp(&b.temp_c));

    if temp_c <= pts[0].temp_c {
        return pts[0].speed_pct.min(100);
    }
    let last = pts.len() - 1;
    if temp_c >= pts[last].temp_c {
        return pts[last].speed_pct.min(100);
    }
    for win in pts.windows(2) {
        let a = &win[0];
        let b = &win[1];
        if temp_c >= a.temp_c && temp_c <= b.temp_c {
            let span = (b.temp_c - a.temp_c).max(f32::EPSILON);
            let t = (temp_c - a.temp_c) / span;
            let spd = a.speed_pct as f32 + t * (b.speed_pct as f32 - a.speed_pct as f32);
            return spd.round().clamp(0.0, 100.0) as u8;
        }
    }
    pts[last].speed_pct.min(100)
}

pub fn default_curves() -> Vec<FanCurve> {
    vec![
        FanCurve {
            name: "Silent".to_string(),
            points: vec![
                FanCurvePoint {
                    temp_c: 40.0,
                    speed_pct: 30,
                },
                FanCurvePoint {
                    temp_c: 55.0,
                    speed_pct: 35,
                },
                FanCurvePoint {
                    temp_c: 70.0,
                    speed_pct: 55,
                },
                FanCurvePoint {
                    temp_c: 82.0,
                    speed_pct: 78,
                },
                FanCurvePoint {
                    temp_c: 90.0,
                    speed_pct: 100,
                },
            ],
        },
        FanCurve {
            name: "Balanced".to_string(),
            points: vec![
                FanCurvePoint {
                    temp_c: 40.0,
                    speed_pct: 30,
                },
                FanCurvePoint {
                    temp_c: 55.0,
                    speed_pct: 45,
                },
                FanCurvePoint {
                    temp_c: 68.0,
                    speed_pct: 65,
                },
                FanCurvePoint {
                    temp_c: 80.0,
                    speed_pct: 85,
                },
                FanCurvePoint {
                    temp_c: 88.0,
                    speed_pct: 100,
                },
            ],
        },
        FanCurve {
            name: "Aggressive".to_string(),
            points: vec![
                FanCurvePoint {
                    temp_c: 35.0,
                    speed_pct: 40,
                },
                FanCurvePoint {
                    temp_c: 50.0,
                    speed_pct: 60,
                },
                FanCurvePoint {
                    temp_c: 65.0,
                    speed_pct: 80,
                },
                FanCurvePoint {
                    temp_c: 78.0,
                    speed_pct: 100,
                },
            ],
        },
    ]
}

/// Validates and clamps a custom fan speed request against hardware safety rules.
pub fn validate_fan_speed(
    speed_pct: u8,
    safety: &FanSafetyConfig,
    temp_c: Option<f32>,
) -> Result<u8> {
    if speed_pct > 100 {
        return Err(RustSenseError::SafetyViolation(format!(
            "fan speed {speed_pct}% exceeds 100%"
        )));
    }
    let min_floor = match temp_c {
        Some(t) if t >= 80.0 => safety.min_custom_percent.max(70),
        Some(t) if t >= 70.0 => safety.min_custom_percent.max(50),
        _ => safety.min_custom_percent,
    };
    let clamped = speed_pct.clamp(min_floor, safety.max_custom_percent.min(100));
    Ok(clamped)
}

#[derive(Debug, Clone)]
pub struct FanController {
    safety: FanSafetyConfig,
    state: FanControlState,
    active_curve: Option<FanCurve>,
    last_cpu_eval_temp: Option<f32>,
    last_gpu_eval_temp: Option<f32>,
    emergency_active: bool,
}

impl FanController {
    pub fn new(safety: FanSafetyConfig) -> Self {
        Self {
            safety,
            state: FanControlState::default(),
            active_curve: None,
            last_cpu_eval_temp: None,
            last_gpu_eval_temp: None,
            emergency_active: false,
        }
    }

    pub fn safety(&self) -> &FanSafetyConfig {
        &self.safety
    }

    pub fn state(&self) -> &FanControlState {
        &self.state
    }

    pub fn active_curve(&self) -> Option<&FanCurve> {
        self.active_curve.as_ref()
    }

    pub fn set_mode(&mut self, mode: FanMode) {
        self.state.mode = mode;
        if mode != FanMode::Custom {
            self.active_curve = None;
        }
        if mode == FanMode::Auto {
            for target in &mut self.state.targets {
                target.auto = true;
            }
        } else if mode == FanMode::Max {
            for target in &mut self.state.targets {
                target.auto = false;
                target.speed_pct = 100;
            }
        }
    }

    pub fn set_curve(&mut self, curve: FanCurve) {
        self.active_curve = Some(curve);
        self.state.mode = FanMode::Custom;
        for target in &mut self.state.targets {
            target.auto = false;
        }
    }

    pub fn clear_curve(&mut self) {
        self.active_curve = None;
    }

    pub fn set_custom_target(
        &mut self,
        fan_name: &str,
        auto: bool,
        speed_pct: u8,
        current_temp: Option<f32>,
    ) -> Result<CustomFanTarget> {
        let clamped = if auto {
            speed_pct.min(100)
        } else {
            validate_fan_speed(speed_pct, &self.safety, current_temp)?
        };
        self.state.mode = FanMode::Custom;
        if let Some(existing) = self
            .state
            .targets
            .iter_mut()
            .find(|t| t.fan_name.eq_ignore_ascii_case(fan_name))
        {
            existing.auto = auto;
            existing.speed_pct = clamped;
            return Ok(existing.clone());
        }
        let target = CustomFanTarget {
            fan_name: fan_name.to_uppercase(),
            fan_index: 0,
            auto,
            speed_pct: clamped,
        };
        self.state.targets.push(target.clone());
        Ok(target)
    }

    /// Evaluates thermal emergency guard and optional active fan curve with hysteresis.
    /// Returns `Some(state)` if the caller should push an updated command to hardware.
    pub fn tick(
        &mut self,
        cpu_temp_c: Option<f32>,
        gpu_temp_c: Option<f32>,
    ) -> Option<FanControlState> {
        let cpu_hot = cpu_temp_c.is_some_and(|t| t >= self.safety.cpu_emergency_temp_c);
        let gpu_hot = gpu_temp_c.is_some_and(|t| t >= self.safety.gpu_emergency_temp_c);
        let cpu_cool = cpu_temp_c.map_or(true, |t| {
            t <= self.safety.cpu_emergency_temp_c - self.safety.hysteresis_c - 2.0
        });
        let gpu_cool = gpu_temp_c.map_or(true, |t| {
            t <= self.safety.gpu_emergency_temp_c - self.safety.hysteresis_c - 2.0
        });

        if (cpu_hot || gpu_hot) && !self.emergency_active {
            self.emergency_active = true;
            self.state.emergency_override_active = true;
            let mut override_state = self.state.clone();
            override_state.mode = FanMode::Max;
            for t in &mut override_state.targets {
                t.auto = false;
                t.speed_pct = 100;
            }
            tracing::warn!(
                ?cpu_temp_c,
                ?gpu_temp_c,
                "Emergency thermal override activated — forcing Max fans"
            );
            return Some(override_state);
        }

        if self.emergency_active {
            if cpu_cool && gpu_cool {
                self.emergency_active = false;
                self.state.emergency_override_active = false;
                tracing::info!("Temperatures recovered — clearing emergency thermal override");
                return Some(self.state.clone());
            }
            return None;
        }

        let curve = self.active_curve.clone()?;
        if self.state.mode != FanMode::Custom {
            return None;
        }

        let mut changed = false;
        if let Some(cpu_t) = cpu_temp_c {
            let need_update = self.last_cpu_eval_temp.map_or(true, |prev| {
                (cpu_t - prev).abs() >= self.safety.hysteresis_c
            });
            if need_update {
                self.last_cpu_eval_temp = Some(cpu_t);
                let spd =
                    validate_fan_speed(evaluate_curve(&curve, cpu_t), &self.safety, Some(cpu_t))
                        .unwrap_or(100);
                if let Some(target) = self.state.targets.iter_mut().find(|t| t.fan_name == "CPU") {
                    if target.speed_pct != spd || target.auto {
                        target.auto = false;
                        target.speed_pct = spd;
                        changed = true;
                    }
                }
            }
        }
        if let Some(gpu_t) = gpu_temp_c {
            let need_update = self.last_gpu_eval_temp.map_or(true, |prev| {
                (gpu_t - prev).abs() >= self.safety.hysteresis_c
            });
            if need_update {
                self.last_gpu_eval_temp = Some(gpu_t);
                let spd =
                    validate_fan_speed(evaluate_curve(&curve, gpu_t), &self.safety, Some(gpu_t))
                        .unwrap_or(100);
                if let Some(target) = self.state.targets.iter_mut().find(|t| t.fan_name == "GPU") {
                    if target.speed_pct != spd || target.auto {
                        target.auto = false;
                        target.speed_pct = spd;
                        changed = true;
                    }
                }
            }
        }

        changed.then(|| self.state.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_interpolation_works() {
        let curve = &default_curves()[1]; // Balanced
        assert_eq!(evaluate_curve(curve, 25.0), 30);
        assert_eq!(evaluate_curve(curve, 55.0), 45);
        assert_eq!(evaluate_curve(curve, 95.0), 100);
        let mid = evaluate_curve(curve, 47.5);
        assert!((35..=40).contains(&mid), "unexpected midpoint {mid}");
    }

    #[test]
    fn safety_clamps_under_load() {
        let cfg = FanSafetyConfig::default();
        assert_eq!(validate_fan_speed(5, &cfg, Some(50.0)).unwrap(), 30);
        assert_eq!(validate_fan_speed(20, &cfg, Some(72.0)).unwrap(), 50);
        assert_eq!(validate_fan_speed(30, &cfg, Some(84.0)).unwrap(), 70);
        assert!(validate_fan_speed(105, &cfg, Some(50.0)).is_err());
    }

    #[test]
    fn emergency_override_triggers_and_recovers() {
        let mut ctrl = FanController::new(FanSafetyConfig::default());
        ctrl.set_mode(FanMode::Auto);
        let triggered = ctrl.tick(Some(94.0), Some(60.0)).expect("should override");
        assert_eq!(triggered.mode, FanMode::Max);
        assert!(triggered.emergency_override_active);

        // Still hot — no repeated override
        assert!(ctrl.tick(Some(90.0), Some(60.0)).is_none());

        // Recovered below hysteresis threshold
        let recovered = ctrl.tick(Some(84.0), Some(55.0)).expect("should recover");
        assert_eq!(recovered.mode, FanMode::Auto);
        assert!(!recovered.emergency_override_active);
    }
}
