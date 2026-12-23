use rustsense_core::{
    AudioMode, CapabilityReport, DeviceToggles, FanControlState, Result, TelemetrySnapshot,
};

/// Hardware abstraction layer implemented by live and mock backends.
pub trait HardwareBackend: Send {
    fn name(&self) -> &str;
    fn capabilities(&self) -> &CapabilityReport;
    fn read_telemetry(&mut self) -> Result<TelemetrySnapshot>;
    fn read_fan_state(&mut self) -> Result<FanControlState>;
    fn apply_fan_state(&mut self, state: &FanControlState) -> Result<()>;
    fn read_toggles(&mut self) -> Result<DeviceToggles>;
    fn set_backlight_30s(&mut self, enabled: bool) -> Result<()>;
    fn set_sticky_key(&mut self, enabled: bool) -> Result<()>;
    fn set_win_key(&mut self, enabled: bool) -> Result<()>;
    fn set_sound_mode(&mut self, mode: AudioMode) -> Result<()>;
    fn set_display_power_saver(&mut self, enabled: bool) -> Result<()>;
}

