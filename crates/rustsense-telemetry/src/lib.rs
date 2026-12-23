use rustsense_core::{RingBuffer, TelemetrySnapshot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingPolicy {
    pub active_interval_ms: u64,
    pub idle_interval_ms: u64,
    pub battery_saver_interval_ms: u64,
    pub history_capacity: usize,
}

impl Default for SamplingPolicy {
    fn default() -> Self {
        Self {
            active_interval_ms: 1000,
            idle_interval_ms: 2500,
            battery_saver_interval_ms: 5000,
            history_capacity: 300,
        }
    }
}

impl SamplingPolicy {
    pub fn effective_interval_ms(&self, ui_active: bool, on_battery: bool) -> u64 {
        if on_battery && !ui_active {
            self.battery_saver_interval_ms
        } else if ui_active {
            self.active_interval_ms
        } else {
            self.idle_interval_ms
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelemetryStats {
    pub sample_count: usize,
    pub cpu_temp_min: Option<f32>,
    pub cpu_temp_max: Option<f32>,
    pub cpu_temp_avg: Option<f32>,
    pub gpu_temp_max: Option<f32>,
    pub cpu_usage_avg: f32,
    pub cpu_fan_max_rpm: Option<u32>,
    pub gpu_fan_max_rpm: Option<u32>,
}

/// Bounded telemetry history store with summary statistics and CSV/JSON export.
#[derive(Debug, Clone)]
pub struct TelemetryHistory {
    ring: RingBuffer<TelemetrySnapshot>,
}

impl TelemetryHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            ring: RingBuffer::new(capacity),
        }
    }

    pub fn push(&mut self, snapshot: TelemetrySnapshot) {
        self.ring.push(snapshot);
    }

    pub fn latest(&self) -> Option<&TelemetrySnapshot> {
        self.ring.back()
    }

    pub fn len(&self) -> usize {
        self.ring.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ring.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &TelemetrySnapshot> {
        self.ring.iter()
    }

    pub fn recent(&self, max_samples: usize) -> Vec<TelemetrySnapshot> {
        let skip = self.ring.len().saturating_sub(max_samples);
        self.ring.iter().skip(skip).cloned().collect()
    }

    pub fn clear(&mut self) {
        self.ring.clear();
    }

    pub fn stats(&self) -> TelemetryStats {
        let mut s = TelemetryStats {
            sample_count: self.ring.len(),
            ..Default::default()
        };
        if self.ring.is_empty() {
            return s;
        }
        let mut cpu_temp_sum = 0.0f32;
        let mut cpu_temp_cnt = 0usize;
        let mut cpu_usage_sum = 0.0f32;
        for snap in self.ring.iter() {
            cpu_usage_sum += snap.cpu_usage_pct;
            if let Some(t) = snap.cpu_temp_c {
                s.cpu_temp_min = Some(s.cpu_temp_min.map_or(t, |m| m.min(t)));
                s.cpu_temp_max = Some(s.cpu_temp_max.map_or(t, |m| m.max(t)));
                cpu_temp_sum += t;
                cpu_temp_cnt += 1;
            }
            if let Some(gt) = snap.gpu.as_ref().and_then(|g| g.temperature_c) {
                s.gpu_temp_max = Some(s.gpu_temp_max.map_or(gt, |m| m.max(gt)));
            }
            if let Some(rpm) = snap.cpu_fan_rpm {
                s.cpu_fan_max_rpm = Some(s.cpu_fan_max_rpm.map_or(rpm, |m| m.max(rpm)));
            }
            if let Some(rpm) = snap.gpu_fan_rpm {
                s.gpu_fan_max_rpm = Some(s.gpu_fan_max_rpm.map_or(rpm, |m| m.max(rpm)));
            }
        }
        s.cpu_usage_avg = cpu_usage_sum / self.ring.len() as f32;
        if cpu_temp_cnt > 0 {
            s.cpu_temp_avg = Some(cpu_temp_sum / cpu_temp_cnt as f32);
        }
        s
    }

    pub fn export_csv(&self) -> String {
        let mut out = String::from(
            "timestamp_ms,cpu_temp_c,sys_temp_c,cpu_usage_pct,cpu_freq_mhz,cpu_fan_rpm,gpu_fan_rpm,ram_usage_pct,gpu_temp_c,gpu_usage_pct,gpu_power_w,battery_pct,ac_online\n",
        );
        for snap in self.ring.iter() {
            let fmt_f = |v: Option<f32>| v.map_or(String::new(), |x| format!("{x:.1}"));
            let fmt_u = |v: Option<u32>| v.map_or(String::new(), |x| x.to_string());
            let g_temp = snap.gpu.as_ref().and_then(|g| g.temperature_c);
            let g_use = snap.gpu.as_ref().and_then(|g| g.usage_pct);
            let g_pwr = snap.gpu.as_ref().and_then(|g| g.power_watts);
            let batt = snap
                .battery
                .percent
                .map_or(String::new(), |x| x.to_string());
            out.push_str(&format!(
                "{},{},{},{:.1},{},{},{},{:.1},{},{},{},{},{}\n",
                snap.timestamp_ms,
                fmt_f(snap.cpu_temp_c),
                fmt_f(snap.sys_temp_c),
                snap.cpu_usage_pct,
                fmt_f(snap.cpu_freq_mhz),
                fmt_u(snap.cpu_fan_rpm),
                fmt_u(snap.gpu_fan_rpm),
                snap.ram_usage_pct,
                fmt_f(g_temp),
                fmt_f(g_use),
                fmt_f(g_pwr),
                batt,
                snap.battery.ac_online,
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_stats_and_csv() {
        let mut h = TelemetryHistory::new(4);
        for i in 0..5 {
            h.push(TelemetrySnapshot {
                timestamp_ms: 1000 * i,
                cpu_temp_c: Some(50.0 + i as f32 * 5.0),
                cpu_usage_pct: 10.0 + i as f32 * 2.0,
                cpu_fan_rpm: Some(2500 + i as u32 * 100),
                ..Default::default()
            });
        }
        assert_eq!(h.len(), 4);
        let st = h.stats();
        assert_eq!(st.cpu_temp_min, Some(55.0));
        assert_eq!(st.cpu_temp_max, Some(70.0));
        assert_eq!(st.cpu_fan_max_rpm, Some(2900));
        let csv = h.export_csv();
        assert_eq!(csv.lines().count(), 5);
    }
}
