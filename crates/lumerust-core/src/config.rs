use crate::wallpaper::{MonitorMode, ScaleMode, WallpaperSource};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartPauseConfig {
    pub pause_on_fullscreen: bool,
    pub pause_on_maximized: bool,
    pub pause_on_battery: bool,
    pub pause_on_power_saver: bool,
    pub pause_on_screen_lock: bool,
}

impl Default for SmartPauseConfig {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            pause_on_maximized: false,
            pause_on_battery: true,
            pause_on_power_saver: true,
            pause_on_screen_lock: true,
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
    /// Target FPS cap (e.g., 30 or 60)
    pub fps_cap: u32,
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
            hardware_decode: true,
            fade_duration_ms: 450,
            scale_mode: ScaleMode::Fill,
        }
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
        self.performance.fade_duration_ms = self.performance.fade_duration_ms.clamp(0, 3000);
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
        cfg.performance.fps_cap = 60;
        cfg.audio.muted = false;
        cfg.audio.volume = 0.7;
        let encoded = toml::to_string_pretty(&cfg).unwrap();
        let decoded: Config = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.performance.fps_cap, 60);
        assert!(!decoded.audio.muted);
        assert!((decoded.audio.volume - 0.7).abs() < 1e-6);
    }

    #[test]
    fn sanitizes_out_of_range_values() {
        let mut cfg = Config::default();
        cfg.performance.fps_cap = 999;
        cfg.audio.volume = 2.5;
        cfg.playlist.interval_minutes = 0;
        cfg.sanitize();
        assert_eq!(cfg.performance.fps_cap, 144);
        assert_eq!(cfg.audio.volume, 1.0);
        assert_eq!(cfg.playlist.interval_minutes, 1);
    }
}
