use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltinShader {
    #[default]
    AuroraFlow,
    DeepNebula,
    CyberGrid,
}

impl BuiltinShader {
    pub const ALL: &'static [BuiltinShader] = &[
        BuiltinShader::AuroraFlow,
        BuiltinShader::DeepNebula,
        BuiltinShader::CyberGrid,
    ];

    pub fn slug(&self) -> &'static str {
        match self {
            BuiltinShader::AuroraFlow => "aurora-flow",
            BuiltinShader::DeepNebula => "deep-nebula",
            BuiltinShader::CyberGrid => "cyber-grid",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            BuiltinShader::AuroraFlow => "Aurora Flow",
            BuiltinShader::DeepNebula => "Deep Nebula",
            BuiltinShader::CyberGrid => "Cyber Grid",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug.trim().to_ascii_lowercase().as_str() {
            "aurora" | "aurora-flow" | "aurora_flow" => Some(Self::AuroraFlow),
            "nebula" | "deep-nebula" | "deep_nebula" => Some(Self::DeepNebula),
            "cyber" | "grid" | "cyber-grid" | "cyber_grid" => Some(Self::CyberGrid),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ScaleMode {
    #[default]
    Fill,
    Fit,
    Stretch,
    Center,
}

impl ScaleMode {
    pub const ALL: &'static [ScaleMode] = &[
        ScaleMode::Fill,
        ScaleMode::Fit,
        ScaleMode::Stretch,
        ScaleMode::Center,
    ];

    pub fn as_u32(&self) -> u32 {
        match self {
            ScaleMode::Fill => 0,
            ScaleMode::Fit => 1,
            ScaleMode::Stretch => 2,
            ScaleMode::Center => 3,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ScaleMode::Fill => "Fill",
            ScaleMode::Fit => "Fit",
            ScaleMode::Stretch => "Stretch",
            ScaleMode::Center => "Center",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MonitorMode {
    #[default]
    PerMonitor,
    Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WallpaperKind {
    Video,
    Image,
    Gif,
    BuiltinShader,
    CustomShader,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum WallpaperSource {
    Video { path: PathBuf },
    Image { path: PathBuf },
    Gif { path: PathBuf },
    BuiltinShader { shader: BuiltinShader },
    CustomShader { path: PathBuf },
}

impl Default for WallpaperSource {
    fn default() -> Self {
        Self::BuiltinShader {
            shader: BuiltinShader::AuroraFlow,
        }
    }
}

impl WallpaperSource {
    pub fn from_path(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        match ext.as_str() {
            "mp4" | "webm" | "mkv" | "mov" | "avi" | "m4v" => Ok(Self::Video { path }),
            "gif" => Ok(Self::Gif { path }),
            "png" | "jpg" | "jpeg" | "webp" | "bmp" => Ok(Self::Image { path }),
            "wgsl" | "glsl" | "frag" => Ok(Self::CustomShader { path }),
            other => anyhow::bail!(
                "Unsupported wallpaper file extension '.{other}'. Supported: mp4, webm, mkv, gif, png, jpg, webp, wgsl, glsl"
            ),
        }
    }

    pub fn kind(&self) -> WallpaperKind {
        match self {
            Self::Video { .. } => WallpaperKind::Video,
            Self::Image { .. } => WallpaperKind::Image,
            Self::Gif { .. } => WallpaperKind::Gif,
            Self::BuiltinShader { .. } => WallpaperKind::BuiltinShader,
            Self::CustomShader { .. } => WallpaperKind::CustomShader,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Video { path } | Self::Image { path } | Self::Gif { path } | Self::CustomShader { path } => {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| path.display().to_string())
            }
            Self::BuiltinShader { shader } => format!("Shader: {}", shader.display_name()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_wallpaper_types_from_extension() {
        assert_eq!(
            WallpaperSource::from_path("cyberpunk.mp4").unwrap().kind(),
            WallpaperKind::Video
        );
        assert_eq!(
            WallpaperSource::from_path("loop.GIF").unwrap().kind(),
            WallpaperKind::Gif
        );
        assert_eq!(
            WallpaperSource::from_path("nebula.wgsl").unwrap().kind(),
            WallpaperKind::CustomShader
        );
        assert!(WallpaperSource::from_path("notes.txt").is_err());
    }

    #[test]
    fn parses_builtin_shader_slugs() {
        assert_eq!(
            BuiltinShader::from_slug("aurora-flow"),
            Some(BuiltinShader::AuroraFlow)
        );
        assert_eq!(
            BuiltinShader::from_slug("nebula"),
            Some(BuiltinShader::DeepNebula)
        );
        assert_eq!(
            BuiltinShader::from_slug("cyber-grid"),
            Some(BuiltinShader::CyberGrid)
        );
        assert_eq!(BuiltinShader::from_slug("unknown"), None);
    }
}
