use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FeatureStatus {
    /// Confirmed supported and verified on actual hardware.
    HardwareVerified,
    /// Detected as supported by service/firmware metadata; write path gated or pending live confirmation.
    Supported,
    /// Available through software/OS APIs (e.g., Windows Power Plans).
    SoftwareManaged,
    /// Running against simulated mock hardware.
    Simulated,
    /// Explicitly unsupported on this hardware/BIOS.
    Unsupported,
    /// Could not be probed (e.g., missing elevation or offline service).
    Unknown,
}

impl FeatureStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::HardwareVerified => "Verified",
            Self::Supported => "Supported",
            Self::SoftwareManaged => "OS Managed",
            Self::Simulated => "Simulated",
            Self::Unsupported => "Unsupported",
            Self::Unknown => "Unknown",
        }
    }

    pub fn is_available(self) -> bool {
        matches!(
            self,
            Self::HardwareVerified | Self::Supported | Self::SoftwareManaged | Self::Simulated
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GpuModeCapability {
    pub discrete_supported: bool,
    pub dgpu_mode_flag: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityReport {
    pub model_name: String,
    pub backend_name: String,
    pub agent_service_version: Option<String>,
    pub ec_hid_supported: bool,
    pub ec_hid_version: Option<String>,
    pub ec_hid_oc_capability: Option<u32>,
    pub telemetry_cpu: FeatureStatus,
    pub telemetry_gpu: FeatureStatus,
    pub telemetry_fans: FeatureStatus,
    pub telemetry_battery: FeatureStatus,
    pub telemetry_network: FeatureStatus,
    pub fan_control: FeatureStatus,
    pub performance_profiles: FeatureStatus,
    pub gpu_overclocking: FeatureStatus,
    pub gpu_mode_switch: FeatureStatus,
    pub gpu_mode_detail: GpuModeCapability,
    pub audio_modes: FeatureStatus,
    pub supported_audio_modes: Vec<String>,
    pub keyboard_lighting: FeatureStatus,
    pub keyboard_led_type: Option<u32>,
    pub keyboard_color_control: bool,
    pub lightbar_type: Option<u32>,
    pub backlight_30s_timeout: FeatureStatus,
    pub sticky_key_control: FeatureStatus,
    pub win_key_lock: FeatureStatus,
    pub battery_boost: FeatureStatus,
    pub display_power_saver: FeatureStatus,
    pub lcd_overdrive: FeatureStatus,
    pub custom_boot_logo: FeatureStatus,
    pub custom_boot_logo_resolution: Option<String>,
    pub fan_specs: Vec<FanSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanSpec {
    pub name: String,
    pub index: u32,
    pub min_speed_pct: u8,
    pub max_speed_pct: u8,
}

impl Default for CapabilityReport {
    fn default() -> Self {
        Self {
            model_name: "Unknown".to_string(),
            backend_name: "Uninitialized".to_string(),
            agent_service_version: None,
            ec_hid_supported: false,
            ec_hid_version: None,
            ec_hid_oc_capability: None,
            telemetry_cpu: FeatureStatus::Unknown,
            telemetry_gpu: FeatureStatus::Unknown,
            telemetry_fans: FeatureStatus::Unknown,
            telemetry_battery: FeatureStatus::Unknown,
            telemetry_network: FeatureStatus::Unknown,
            fan_control: FeatureStatus::Unknown,
            performance_profiles: FeatureStatus::SoftwareManaged,
            gpu_overclocking: FeatureStatus::Unsupported,
            gpu_mode_switch: FeatureStatus::Unknown,
            gpu_mode_detail: GpuModeCapability::default(),
            audio_modes: FeatureStatus::Unknown,
            supported_audio_modes: Vec::new(),
            keyboard_lighting: FeatureStatus::Unknown,
            keyboard_led_type: None,
            keyboard_color_control: false,
            lightbar_type: None,
            backlight_30s_timeout: FeatureStatus::Unknown,
            sticky_key_control: FeatureStatus::Unknown,
            win_key_lock: FeatureStatus::Unknown,
            battery_boost: FeatureStatus::Unknown,
            display_power_saver: FeatureStatus::Unknown,
            lcd_overdrive: FeatureStatus::Unsupported,
            custom_boot_logo: FeatureStatus::Unknown,
            custom_boot_logo_resolution: None,
            fan_specs: Vec::new(),
        }
    }
}

