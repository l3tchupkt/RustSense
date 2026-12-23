use rustsense_core::{
    now_epoch_ms, AudioMode, BatterySnapshot, CapabilityReport, DeviceToggles, FanControlState,
    FanMode, FanSpec, FeatureStatus, GpuModeCapability, GpuTelemetry, Result, TelemetrySnapshot,
};

use crate::backend::HardwareBackend;

/// Deterministic simulated hardware backend for tests, CI, and UI demos.
pub struct MockBackend {
    caps: CapabilityReport,
    fan_state: FanControlState,
    toggles: DeviceToggles,
    tick: u64,
}

impl MockBackend {
    pub fn new() -> Self {
        let caps = CapabilityReport {
            model_name: "Mock Nitro ANV15-52".to_string(),
            backend_name: "MockBackend (Simulated)".to_string(),
            agent_service_version: Some("1.2.2109.2-mock".to_string()),
            ec_hid_supported: true,
            ec_hid_version: Some("0.6".to_string()),
            ec_hid_oc_capability: Some(4),
            telemetry_cpu: FeatureStatus::Simulated,
            telemetry_gpu: FeatureStatus::Simulated,
            telemetry_fans: FeatureStatus::Simulated,
            telemetry_battery: FeatureStatus::Simulated,
            telemetry_network: FeatureStatus::Simulated,
            fan_control: FeatureStatus::Simulated,
            performance_profiles: FeatureStatus::Simulated,
            gpu_overclocking: FeatureStatus::Unsupported,
            gpu_mode_switch: FeatureStatus::Simulated,
            gpu_mode_detail: GpuModeCapability {
                discrete_supported: true,
                dgpu_mode_flag: 1,
            },
            audio_modes: FeatureStatus::Simulated,
            supported_audio_modes: vec![
                "MUSIC".into(),
                "MOVIE".into(),
                "VOICE".into(),
                "STRATEGY".into(),
                "RPG".into(),
                "SHOOTER".into(),
                "CUSTOM_AUDIO".into(),
                "AUTOMATIC".into(),
            ],
            keyboard_lighting: FeatureStatus::Simulated,
            keyboard_led_type: Some(1),
            keyboard_color_control: true,
            lightbar_type: Some(2),
            backlight_30s_timeout: FeatureStatus::Simulated,
            sticky_key_control: FeatureStatus::Simulated,
            win_key_lock: FeatureStatus::Simulated,
            battery_boost: FeatureStatus::Simulated,
            display_power_saver: FeatureStatus::Simulated,
            lcd_overdrive: FeatureStatus::Unsupported,
            custom_boot_logo: FeatureStatus::Simulated,
            custom_boot_logo_resolution: Some("1920,1080".into()),
            fan_specs: vec![
                FanSpec {
                    name: "CPU".into(),
                    index: 0,
                    min_speed_pct: 0,
                    max_speed_pct: 100,
                },
                FanSpec {
                    name: "GPU".into(),
                    index: 0,
                    min_speed_pct: 0,
                    max_speed_pct: 100,
                },
            ],
        };
        Self {
            caps,
            fan_state: FanControlState::default(),
            toggles: DeviceToggles {
                backlight_30s: Some(false),
                sticky_key: Some(false),
                win_key_enabled: Some(true),
                battery_boost: Some(true),
                display_power_saver: Some(true),
                sound_mode: Some(AudioMode::Automatic),
            },
            tick: 0,
        }
    }
}

impl Default for MockBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl HardwareBackend for MockBackend {
    fn name(&self) -> &str {
        &self.caps.backend_name
    }

    fn capabilities(&self) -> &CapabilityReport {
        &self.caps
    }

    fn read_telemetry(&mut self) -> Result<TelemetrySnapshot> {
        self.tick = self.tick.wrapping_add(1);
        let phase = (self.tick as f32 * 0.25).sin();
        let fan_boost = match self.fan_state.mode {
            FanMode::Max => 2400u32,
            FanMode::Custom => {
                let avg = self
                    .fan_state
                    .targets
                    .iter()
                    .map(|t| t.speed_pct as u32)
                    .sum::<u32>()
                    / self.fan_state.targets.len().max(1) as u32;
                avg * 25
            }
            FanMode::Auto => 0,
        };
        let cpu_temp = 58.0 + phase * 6.0 - (fan_boost as f32 * 0.002);
        let gpu_temp = 52.0 + phase * 5.0;

        Ok(TelemetrySnapshot {
            timestamp_ms: now_epoch_ms(),
            cpu_temp_c: Some(cpu_temp),
            sys_temp_c: Some(49.0 + phase * 3.0),
            cpu_usage_pct: (24.0 + phase * 14.0).clamp(1.0, 100.0),
            cpu_freq_mhz: Some(3400.0 + phase * 450.0),
            cpu_max_freq_mhz: Some(5000.0),
            cpu_core_freqs_mhz: vec![3400.0; 12],
            cpu_fan_rpm: Some(2600 + fan_boost + ((phase + 1.0) * 180.0) as u32),
            gpu_fan_rpm: Some(2900 + fan_boost + ((phase + 1.0) * 160.0) as u32),
            sys_fan_rpm: Some(2600 + fan_boost),
            ram_usage_pct: 54.0 + phase * 4.0,
            ram_used_mb: 8700.0 + phase * 600.0,
            ram_total_mb: 16072.0,
            ram_freq_mhz: Some(3200.0),
            gpu: Some(GpuTelemetry {
                name: "Mock RTX 5050 Laptop GPU".into(),
                driver_version: Some("616.92".into()),
                temperature_c: Some(gpu_temp),
                usage_pct: Some((38.0 + phase * 22.0).clamp(0.0, 100.0)),
                clock_mhz: Some(1150),
                max_clock_mhz: Some(3090),
                mem_clock_mhz: Some(9001),
                vram_used_mb: Some(1420),
                vram_total_mb: Some(8151),
                power_watts: Some(18.5 + phase * 6.0),
                is_idle: false,
            }),
            battery: BatterySnapshot {
                present: true,
                percent: Some(80),
                ac_online: true,
                charging: false,
                full_charge_capacity_mwh: Some(71425),
                design_capacity_mwh: Some(75000),
                remaining_capacity_mwh: Some(57140),
                voltage_mv: Some(15305),
                cycle_count: Some(26),
                charge_rate_mw: Some(0),
            },
            wifi_down_kbps: 310.0 + phase * 120.0,
            wifi_up_kbps: 64.0 + phase * 20.0,
            eth_down_kbps: 0.0,
            eth_up_kbps: 0.0,
            total_power_watts: Some(28.0 + phase * 6.0),
            active_refresh_hz: Some(165),
            source_tag: "mock".into(),
        })
    }

    fn read_fan_state(&mut self) -> Result<FanControlState> {
        Ok(self.fan_state.clone())
    }

    fn apply_fan_state(&mut self, state: &FanControlState) -> Result<()> {
        self.fan_state = state.clone();
        Ok(())
    }

    fn read_toggles(&mut self) -> Result<DeviceToggles> {
        Ok(self.toggles.clone())
    }

    fn set_backlight_30s(&mut self, enabled: bool) -> Result<()> {
        self.toggles.backlight_30s = Some(enabled);
        Ok(())
    }

    fn set_sticky_key(&mut self, enabled: bool) -> Result<()> {
        self.toggles.sticky_key = Some(enabled);
        Ok(())
    }

    fn set_win_key(&mut self, enabled: bool) -> Result<()> {
        self.toggles.win_key_enabled = Some(enabled);
        Ok(())
    }

    fn set_sound_mode(&mut self, mode: AudioMode) -> Result<()> {
        self.toggles.sound_mode = Some(mode);
        Ok(())
    }

    fn set_display_power_saver(&mut self, enabled: bool) -> Result<()> {
        self.toggles.display_power_saver = Some(enabled);
        Ok(())
    }
}

