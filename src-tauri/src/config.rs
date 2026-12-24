use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

use crate::error::{VistaraError, VistaraResult};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum QualityTier {
    Live1080,
    #[serde(rename = "2k")]
    Q2K,
    #[serde(rename = "4k")]
    Q4K,
    Custom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PerformanceProfile {
    Performance,
    Balanced,
    Quality,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomQualitySpec {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl Default for CustomQualitySpec {
    fn default() -> Self {
        Self {
            width: 3840,
            height: 2160,
            fps: 60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub theme: String,
    pub reduced_motion: bool,
    pub launch_on_startup: bool,
    pub minimize_to_tray: bool,
    pub default_quality: QualityTier,
    pub custom_quality_spec: CustomQualitySpec,
    pub performance_profile: PerformanceProfile,
    pub pause_on_fullscreen: bool,
    pub pause_on_battery: bool,
    pub hardware_acceleration: bool,
    pub fps_cap: u32,
    pub cache_directory: String,
    pub max_cache_gb: u32,
    pub auto_prune_cache: bool,
    pub concurrent_downloads: u32,
    pub span_across_monitors: bool,
    pub volume: f32,
    pub muted: bool,
    #[serde(default)]
    pub wallhaven_api_key: String,
    #[serde(default = "default_gpu_preference")]
    pub gpu_preference: String,
    #[serde(default)]
    pub schedule_suspended: bool,
    #[serde(default = "default_transition")]
    pub transition_type: String,
    #[serde(default = "default_transition_duration")]
    pub transition_duration_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveEngineConfig {
    pub profile: PerformanceProfile,
    pub effective_fps: u32,
    pub render_scale: f32,
    pub max_particles: u32,
    pub blur_allowed: bool,
    pub gpu_preference: String,
    pub gpu_registry_value: String,
    pub gpu_registry_applied: bool,
    pub gpu_adapter: String,
}

fn default_gpu_preference() -> String {
    "auto".to_string()
}
fn default_transition() -> String {
    "fade".to_string()
}
fn default_transition_duration() -> u32 {
    450
}

impl AppConfig {
    pub fn effective_config(
        &self,
        gpu_adapter: String,
        gpu_registry_applied: bool,
    ) -> EffectiveEngineConfig {
        let (cap, render_scale, max_particles, blur_allowed) = match self.performance_profile {
            PerformanceProfile::Performance => (30, 0.65, 35, false),
            PerformanceProfile::Balanced => (60, 0.85, 80, true),
            PerformanceProfile::Quality => (120, 1.0, 240, true),
            PerformanceProfile::Custom => (u32::MAX, 1.0, 240, true),
        };
        EffectiveEngineConfig {
            profile: self.performance_profile,
            effective_fps: self.fps_cap.min(cap),
            render_scale,
            max_particles,
            blur_allowed,
            gpu_preference: self.gpu_preference.clone(),
            gpu_registry_value: crate::platform::gpu_preference_registry_value(
                &self.gpu_preference,
            )
            .to_string(),
            gpu_registry_applied,
            gpu_adapter,
        }
    }
    pub fn default_with_dirs(cache_dir: &Path) -> Self {
        Self {
            theme: "dark".to_string(),
            reduced_motion: false,
            launch_on_startup: false,
            minimize_to_tray: true,
            default_quality: QualityTier::Q4K,
            custom_quality_spec: CustomQualitySpec::default(),
            performance_profile: PerformanceProfile::Balanced,
            pause_on_fullscreen: true,
            pause_on_battery: true,
            hardware_acceleration: true,
            fps_cap: 60,
            cache_directory: cache_dir.to_string_lossy().to_string(),
            max_cache_gb: 8,
            auto_prune_cache: true,
            concurrent_downloads: 2,
            span_across_monitors: false,
            volume: 0.35,
            muted: true,
            wallhaven_api_key: String::new(),
            gpu_preference: default_gpu_preference(),
            schedule_suspended: false,
            transition_type: default_transition(),
            transition_duration_ms: default_transition_duration(),
        }
    }

    pub fn validate(&mut self) {
        if self.theme != "dark" && self.theme != "light" {
            self.theme = "dark".to_string();
        }
        self.custom_quality_spec.width = self.custom_quality_spec.width.clamp(640, 7680);
        self.custom_quality_spec.height = self.custom_quality_spec.height.clamp(480, 4320);
        self.custom_quality_spec.fps = self.custom_quality_spec.fps.clamp(15, 144);
        self.fps_cap = match self.fps_cap {
            0..=30 => 30,
            31..=60 => 60,
            _ => 120,
        };
        self.max_cache_gb = self.max_cache_gb.clamp(1, 64);
        self.concurrent_downloads = self.concurrent_downloads.clamp(1, 3);
        self.volume = self.volume.clamp(0.0, 1.0);
        self.transition_duration_ms = self.transition_duration_ms.clamp(0, 3000);
    }
}

/// Returns `%LOCALAPPDATA%\Vistara` (or OS-equivalent local data directory).
pub fn app_data_root() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Vistara")
}

/// Safely joins a relative path/filename onto `base`, preventing path traversal.
pub fn safe_join(base: &Path, relative: &str) -> VistaraResult<PathBuf> {
    if relative.is_empty() {
        return Err(VistaraError::Security("Empty path segment".into()));
    }
    let rel_path = Path::new(relative);
    for comp in rel_path.components() {
        match comp {
            Component::Normal(_) => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(VistaraError::Security(format!(
                    "Path traversal or absolute segment rejected: {relative}"
                )));
            }
            Component::CurDir => {}
        }
    }
    Ok(base.join(rel_path))
}

/// Sanitizes an identifier for safe use as a filename stem.
pub fn sanitize_id(raw: &str) -> VistaraResult<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if cleaned.is_empty() {
        return Err(VistaraError::Validation(
            "Identifier contains no safe characters".into(),
        ));
    }
    Ok(cleaned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_blocks_traversal() {
        let base = PathBuf::from("C:\\VistaraCache");
        assert!(safe_join(&base, "../secret.txt").is_err());
        assert!(safe_join(&base, "sub/../../secret.txt").is_err());
        assert!(safe_join(&base, "C:\\Windows\\system32").is_err());
        assert!(safe_join(&base, "obsidian-ridges_4k.jpg").is_ok());
    }

    #[test]
    fn selected_external_cache_path_is_preserved_and_scoped() {
        let root =
            std::env::temp_dir().join(format!("vistara-external-cache-{}", std::process::id()));
        let external = root.join("user-selected-cache");
        let mut cfg = AppConfig::default_with_dirs(&root);
        cfg.cache_directory = external.to_string_lossy().into_owned();
        assert_eq!(Path::new(&cfg.cache_directory), external.as_path());
        assert!(safe_join(&external, "asset.png").is_ok());
        assert!(safe_join(&external, "../outside.png").is_err());
    }

    #[test]
    fn effective_engine_config_applies_profile_limits() {
        let mut cfg = AppConfig::default_with_dirs(Path::new("cache"));
        cfg.fps_cap = 120;
        cfg.performance_profile = PerformanceProfile::Performance;
        let performance = cfg.effective_config("GPU".into(), true);
        assert_eq!(
            (
                performance.effective_fps,
                performance.render_scale,
                performance.max_particles
            ),
            (30, 0.65, 35)
        );
        assert!(!performance.blur_allowed);
        cfg.performance_profile = PerformanceProfile::Balanced;
        let balanced = cfg.effective_config("GPU".into(), true);
        assert_eq!(
            (
                balanced.effective_fps,
                balanced.render_scale,
                balanced.max_particles
            ),
            (60, 0.85, 80)
        );
        cfg.performance_profile = PerformanceProfile::Quality;
        let quality = cfg.effective_config("GPU".into(), true);
        assert_eq!(
            (
                quality.effective_fps,
                quality.render_scale,
                quality.max_particles
            ),
            (120, 1.0, 240)
        );
        cfg.performance_profile = PerformanceProfile::Custom;
        let custom = cfg.effective_config("GPU".into(), true);
        assert_eq!(
            (
                custom.effective_fps,
                custom.render_scale,
                custom.max_particles
            ),
            (120, 1.0, 240)
        );
    }

    #[test]
    fn sanitize_id_strips_unsafe_chars() {
        assert_eq!(sanitize_id("wh-123_abc").unwrap(), "wh-123_abc");
        assert_eq!(sanitize_id("../bad/id!").unwrap(), "badid");
        assert!(sanitize_id("...///").is_err());
    }
}
