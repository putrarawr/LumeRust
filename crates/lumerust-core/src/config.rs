use crate::wallpaper::{MonitorMode, ScaleMode, WallpaperSource};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PowerPreset {
    Eco,
    Balanced,
    Smooth,
}

impl PowerPreset {
    pub const ALL: &'static [PowerPreset] = &[
        PowerPreset::Eco,
        PowerPreset::Balanced,
        PowerPreset::Smooth,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Eco => "Eco",
            Self::Balanced => "Balanced",
            Self::Smooth => "Smooth",
        }
    }

    pub fn detail(&self) -> &'static str {
        match self {
            Self::Eco => "24 fps · 75%",
            Self::Balanced => "30 fps · 100%",
            Self::Smooth => "60 fps · 100%",
        }
    }

    pub fn fps_cap(&self) -> u32 {
        match self {
            Self::Eco => 24,
            Self::Balanced => 30,
            Self::Smooth => 60,
        }
    }

    pub fn render_scale(&self) -> f32 {
        match self {
            Self::Eco => 0.75,
            Self::Balanced => 1.0,
            Self::Smooth => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualGradingConfig {
    /// Brightness multiplier (0.4..=1.5, default 1.0)
    pub brightness: f32,
    /// Contrast multiplier (0.5..=1.5, default 1.0)
    pub contrast: f32,
    /// Saturation multiplier (0.0..=1.8, default 1.0)
    pub saturation: f32,
    /// Edge vignette strength (0.0..=1.0, default 0.0)
    pub vignette: f32,
    /// Subtle dark overlay to keep desktop icons readable (0.0..=0.7, default 0.0)
    pub dim: f32,
}

impl Default for VisualGradingConfig {
    fn default() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            saturation: 1.0,
            vignette: 0.0,
            dim: 0.0,
        }
    }
}

impl VisualGradingConfig {
    pub fn sanitize(&mut self) {
        self.brightness = self.brightness.clamp(0.4, 1.5);
        self.contrast = self.contrast.clamp(0.5, 1.5);
        self.saturation = self.saturation.clamp(0.0, 1.8);
        self.vignette = self.vignette.clamp(0.0, 1.0);
        self.dim = self.dim.clamp(0.0, 0.7);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartPauseConfig {
    pub pause_on_fullscreen: bool,
    pub pause_on_maximized: bool,
    pub pause_on_battery: bool,
    pub pause_on_power_saver: bool,
    pub pause_on_screen_lock: bool,
    pub pause_on_high_temp: bool,
    pub max_cpu_temp_c: f32,
}

impl Default for SmartPauseConfig {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            pause_on_maximized: false,
            pause_on_battery: false,
            pause_on_power_saver: true,
            pause_on_screen_lock: true,
            pause_on_high_temp: true,
            max_cpu_temp_c: 88.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    pub muted: bool,
    /// Volume in range 0.0..=1.0
    pub volume: f32,
    pub auto_mute_on_other_audio: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            muted: true,
            volume: 0.35,
            auto_mute_on_other_audio: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceConfig {
    /// Target FPS cap (e.g., 24, 30, or 60)
    pub fps_cap: u32,
    /// Adaptive video decode scale (0.5..=1.0)
    pub render_scale: f32,
    /// Playback speed multiplier for videos & shaders (0.25..=2.0)
    pub playback_speed: f32,
    /// Prefer hardware video decoding (VA-API / NVDEC)
    pub hardware_decode: bool,
    /// Fade transition duration in milliseconds when switching wallpapers
    pub fade_duration_ms: u32,
    pub scale_mode: ScaleMode,
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            fps_cap: 30,
            render_scale: 1.0,
            playback_speed: 1.0,
            hardware_decode: true,
            fade_duration_ms: 450,
            scale_mode: ScaleMode::Fill,
        }
    }
}

impl PerformanceConfig {
    pub fn apply_preset(&mut self, preset: PowerPreset) {
        self.fps_cap = preset.fps_cap();
        self.render_scale = preset.render_scale();
    }

    pub fn active_preset(&self) -> Option<PowerPreset> {
        PowerPreset::ALL.iter().copied().find(|p| {
            p.fps_cap() == self.fps_cap && (p.render_scale() - self.render_scale).abs() < 0.02
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistConfig {
    pub enabled: bool,
    pub interval_minutes: u64,
    pub shuffle: bool,
    pub items: Vec<WallpaperSource>,
}

impl Default for PlaylistConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_minutes: 15,
            shuffle: false,
            items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Optional forced backend ("auto", "gnome-wayland", "wlr-layer-shell", "x11")
    pub backend: String,
    pub monitor_mode: MonitorMode,
    /// Default wallpaper applied to monitors without an explicit override
    pub default_wallpaper: WallpaperSource,
    /// Optional per-monitor overrides keyed by monitor connector name (e.g. "eDP-1", "HDMI-1")
    pub monitors: BTreeMap<String, WallpaperSource>,
    pub performance: PerformanceConfig,
    pub grading: VisualGradingConfig,
    pub smart_pause: SmartPauseConfig,
    pub audio: AudioConfig,
    pub playlist: PlaylistConfig,
    /// User-imported wallpaper collection (empty by default until the user imports files)
    pub library: Vec<WallpaperSource>,
    /// Mirror a still frame of the live wallpaper into GNOME's static wallpaper
    /// so Overview backdrops and the lock screen match.
    pub sync_system_wallpaper: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            backend: "auto".to_string(),
            monitor_mode: MonitorMode::PerMonitor,
            default_wallpaper: WallpaperSource::default(),
            monitors: BTreeMap::new(),
            performance: PerformanceConfig::default(),
            grading: VisualGradingConfig::default(),
            smart_pause: SmartPauseConfig::default(),
            audio: AudioConfig::default(),
            playlist: PlaylistConfig::default(),
            library: Vec::new(),
            sync_system_wallpaper: true,
        }
    }
}

impl Config {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("lumerust").join("config.toml")
    }

    pub fn load_default() -> anyhow::Result<Self> {
        let path = Self::config_path();
        if !path.exists() {
            return Ok(Self::default());
        }
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> anyhow::Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read config at {}", path.display()))?;
        let mut cfg: Config = toml::from_str(&raw)
            .with_context(|| format!("Failed to parse TOML config at {}", path.display()))?;
        cfg.sanitize();
        Ok(cfg)
    }

    pub fn save_default(&self) -> anyhow::Result<()> {
        let path = Self::config_path();
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config dir {}", parent.display()))?;
        }
        let body = toml::to_string_pretty(self).context("Failed to serialize config to TOML")?;
        std::fs::write(path, body)
            .with_context(|| format!("Failed to write config to {}", path.display()))?;
        Ok(())
    }

    pub fn sanitize(&mut self) {
        self.performance.fps_cap = self.performance.fps_cap.clamp(5, 144);
        self.performance.render_scale = self.performance.render_scale.clamp(0.5, 1.0);
        self.performance.playback_speed = self.performance.playback_speed.clamp(0.25, 2.0);
        self.performance.fade_duration_ms = self.performance.fade_duration_ms.clamp(0, 3000);
        self.grading.sanitize();
        self.smart_pause.max_cpu_temp_c = self.smart_pause.max_cpu_temp_c.clamp(55.0, 95.0);
        self.audio.volume = self.audio.volume.clamp(0.0, 1.0);
        if self.playlist.interval_minutes == 0 {
            self.playlist.interval_minutes = 1;
        }
    }

    pub fn wallpaper_for_monitor(&self, monitor: &str) -> &WallpaperSource {
        match self.monitor_mode {
            MonitorMode::Span => &self.default_wallpaper,
            MonitorMode::PerMonitor => self
                .monitors
                .get(monitor)
                .unwrap_or(&self.default_wallpaper),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_toml_config() {
        let mut cfg = Config::default();
        cfg.performance.apply_preset(PowerPreset::Eco);
        cfg.grading.dim = 0.25;
        cfg.audio.muted = false;
        cfg.audio.volume = 0.7;
        let encoded = toml::to_string_pretty(&cfg).unwrap();
        let decoded: Config = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.performance.fps_cap, 24);
        assert!((decoded.performance.render_scale - 0.75).abs() < 1e-6);
        assert!((decoded.grading.dim - 0.25).abs() < 1e-6);
        assert!(!decoded.audio.muted);
    }

    #[test]
    fn sanitizes_out_of_range_values() {
        let mut cfg = Config::default();
        cfg.performance.fps_cap = 999;
        cfg.performance.render_scale = 0.1;
        cfg.performance.playback_speed = 9.0;
        cfg.grading.brightness = 5.0;
        cfg.audio.volume = 2.5;
        cfg.playlist.interval_minutes = 0;
        cfg.sanitize();
        assert_eq!(cfg.performance.fps_cap, 144);
        assert_eq!(cfg.performance.render_scale, 0.5);
        assert_eq!(cfg.performance.playback_speed, 2.0);
        assert_eq!(cfg.grading.brightness, 1.5);
        assert_eq!(cfg.audio.volume, 1.0);
        assert_eq!(cfg.playlist.interval_minutes, 1);
    }
}
