use std::path::{Path, PathBuf};

use rustsense_core::{AudioMode, FanMode, PerformanceMode, Result, RustSenseError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioProfile {
    pub name: String,
    pub description: String,
    pub performance_mode: PerformanceMode,
    pub fan_mode: FanMode,
    pub cpu_fan_pct: u8,
    pub gpu_fan_pct: u8,
    pub audio_mode: AudioMode,
    pub display_power_saver: bool,
    pub win_key_enabled: bool,
    pub backlight_30s: bool,
    pub linked_apps: Vec<String>,
}

impl ScenarioProfile {
    pub fn presets() -> Vec<Self> {
        vec![
            Self {
                name: "Daily Use".to_string(),
                description: "Balanced acoustics, adaptive display refresh, Automatic DTS audio".to_string(),
                performance_mode: PerformanceMode::Balanced,
                fan_mode: FanMode::Auto,
                cpu_fan_pct: 50,
                gpu_fan_pct: 50,
                audio_mode: AudioMode::Automatic,
                display_power_saver: true,
                win_key_enabled: true,
                backlight_30s: false,
                linked_apps: Vec::new(),
            },
            Self {
                name: "Gaming".to_string(),
                description: "Performance power plan, aggressive cooling, Shooter DTS, Win key locked".to_string(),
                performance_mode: PerformanceMode::Performance,
                fan_mode: FanMode::Auto,
                cpu_fan_pct: 80,
                gpu_fan_pct: 85,
                audio_mode: AudioMode::Shooter,
                display_power_saver: false,
                win_key_enabled: false,
                backlight_30s: false,
                linked_apps: Vec::new(),
            },
            Self {
                name: "Quiet Occasion".to_string(),
                description: "Quiet profile, Display Power Saver enabled, 30s backlight timeout".to_string(),
                performance_mode: PerformanceMode::Quiet,
                fan_mode: FanMode::Auto,
                cpu_fan_pct: 30,
                gpu_fan_pct: 30,
                audio_mode: AudioMode::Music,
                display_power_saver: true,
                win_key_enabled: true,
                backlight_30s: true,
                linked_apps: Vec::new(),
            },
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileStore {
    pub active: String,
    pub profiles: Vec<ScenarioProfile>,
}

impl Default for ProfileStore {
    fn default() -> Self {
        Self {
            active: "Daily Use".to_string(),
            profiles: ScenarioProfile::presets(),
        }
    }
}

impl ProfileStore {
    pub fn default_path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata).join("RustSense").join("profiles.json")
        } else {
            PathBuf::from("profiles.json")
        }
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&ScenarioProfile> {
        self.profiles
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| RustSenseError::ProfileNotFound(name.to_string()))
    }

    pub fn set_active(&mut self, name: &str) -> Result<&ScenarioProfile> {
        let idx = self
            .profiles
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| RustSenseError::ProfileNotFound(name.to_string()))?;
        self.active = self.profiles[idx].name.clone();
        Ok(&self.profiles[idx])
    }

    pub fn upsert(&mut self, profile: ScenarioProfile) {
        if let Some(existing) = self
            .profiles
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&profile.name))
        {
            *existing = profile;
        } else {
            self.profiles.push(profile);
        }
    }

    pub fn delete(&mut self, name: &str) -> Result<()> {
        let before = self.profiles.len();
        self.profiles.retain(|p| !p.name.eq_ignore_ascii_case(name));
        if self.profiles.len() == before {
            return Err(RustSenseError::ProfileNotFound(name.to_string()));
        }
        if self.active.eq_ignore_ascii_case(name) {
            self.active = self
                .profiles
                .first()
                .map(|p| p.name.clone())
                .unwrap_or_default();
        }
        Ok(())
    }

    pub fn rename(&mut self, old_name: &str, new_name: &str) -> Result<()> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(RustSenseError::SafetyViolation("profile name cannot be empty".into()));
        }
        let idx = self
            .profiles
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(old_name))
            .ok_or_else(|| RustSenseError::ProfileNotFound(old_name.to_string()))?;
        let was_active = self.active.eq_ignore_ascii_case(old_name);
        self.profiles[idx].name = trimmed.to_string();
        if was_active {
            self.active = trimmed.to_string();
        }
        Ok(())
    }

    pub fn names(&self) -> Vec<String> {
        self.profiles.iter().map(|p| p.name.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_roundtrip_and_selection() {
        let mut store = ProfileStore::default();
        assert_eq!(store.profiles.len(), 3);
        let gaming = store.set_active("gaming").unwrap();
        assert_eq!(gaming.performance_mode, PerformanceMode::Performance);
        let json = serde_json::to_string(&store).unwrap();
        let restored: ProfileStore = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.active, "Gaming");
    }
}

