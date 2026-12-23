use crate::config::PlaylistConfig;
use crate::wallpaper::WallpaperSource;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct PlaylistController {
    items: Vec<WallpaperSource>,
    index: usize,
    enabled: bool,
    shuffle: bool,
    interval: Duration,
    last_switch: Instant,
}

impl PlaylistController {
    pub fn from_config(cfg: &PlaylistConfig) -> Self {
        Self {
            items: cfg.items.clone(),
            index: 0,
            enabled: cfg.enabled,
            shuffle: cfg.shuffle,
            interval: Duration::from_secs(cfg.interval_minutes.max(1) * 60),
            last_switch: Instant::now(),
        }
    }

    pub fn update_config(&mut self, cfg: &PlaylistConfig) {
        self.items = cfg.items.clone();
        self.enabled = cfg.enabled;
        self.shuffle = cfg.shuffle;
        self.interval = Duration::from_secs(cfg.interval_minutes.max(1) * 60);
        if self.index >= self.items.len() {
            self.index = 0;
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn tick(&mut self) -> Option<WallpaperSource> {
        if !self.enabled || self.items.len() < 2 {
            return None;
        }
        if self.last_switch.elapsed() >= self.interval {
            return self.next();
        }
        None
    }

    pub fn next(&mut self) -> Option<WallpaperSource> {
        if self.items.is_empty() {
            return None;
        }
        if self.shuffle && self.items.len() > 1 {
            // Deterministic lightweight pseudo-random step based on nanosecond clock
            let nanos = self.last_switch.elapsed().subsec_nanos() as usize;
            let step = (nanos % (self.items.len() - 1)) + 1;
            self.index = (self.index + step) % self.items.len();
        } else {
            self.index = (self.index + 1) % self.items.len();
        }
        self.last_switch = Instant::now();
        self.items.get(self.index).cloned()
    }

    pub fn prev(&mut self) -> Option<WallpaperSource> {
        if self.items.is_empty() {
            return None;
        }
        self.index = if self.index == 0 {
            self.items.len() - 1
        } else {
            self.index - 1
        };
        self.last_switch = Instant::now();
        self.items.get(self.index).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallpaper::BuiltinShader;

    #[test]
    fn cycles_forward_and_backward() {
        let cfg = PlaylistConfig {
            enabled: true,
            interval_minutes: 5,
            shuffle: false,
            items: vec![
                WallpaperSource::BuiltinShader {
                    shader: BuiltinShader::AuroraFlow,
                },
                WallpaperSource::BuiltinShader {
                    shader: BuiltinShader::DeepNebula,
                },
                WallpaperSource::BuiltinShader {
                    shader: BuiltinShader::CyberGrid,
                },
            ],
        };
        let mut ctrl = PlaylistController::from_config(&cfg);
        assert_eq!(
            ctrl.next(),
            Some(WallpaperSource::BuiltinShader {
                shader: BuiltinShader::DeepNebula
            })
        );
        assert_eq!(
            ctrl.next(),
            Some(WallpaperSource::BuiltinShader {
                shader: BuiltinShader::CyberGrid
            })
        );
        assert_eq!(
            ctrl.prev(),
            Some(WallpaperSource::BuiltinShader {
                shader: BuiltinShader::DeepNebula
            })
        );
    }
}
