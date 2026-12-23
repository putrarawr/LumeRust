use crate::config::{Config, PowerPreset, VisualGradingConfig};
use crate::wallpaper::{BuiltinShader, ScaleMode, WallpaperSource};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

pub fn socket_path() -> PathBuf {
    if let Some(runtime_dir) = dirs::runtime_dir() {
        runtime_dir.join("lumerust.sock")
    } else {
        PathBuf::from("/tmp/lumerust.sock")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum IpcRequest {
    Ping,
    Status,
    GetConfig,
    SetWallpaper {
        source: WallpaperSource,
        monitor: Option<String>,
    },
    SetShader {
        shader: BuiltinShader,
        monitor: Option<String>,
    },
    Pause,
    Resume,
    TogglePause,
    SetVolume {
        volume: f32,
        muted: Option<bool>,
    },
    SetFps {
        fps: u32,
    },
    SetScale {
        scale: ScaleMode,
    },
    ApplyPreset {
        preset: PowerPreset,
    },
    SetGrading {
        grading: VisualGradingConfig,
    },
    SetPlaybackSpeed {
        speed: f32,
    },
    PlaylistNext,
    PlaylistPrev,
    PlaylistSetEnabled {
        enabled: bool,
    },
    PlaylistAdd {
        source: WallpaperSource,
    },
    PlaylistClear,
    UpdateConfig {
        config: Config,
    },
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub running: bool,
    pub backend: String,
    pub paused: bool,
    pub pause_reason: Option<String>,
    pub active_wallpaper: WallpaperSource,
    pub monitors: Vec<String>,
    pub fps_cap: u32,
    pub muted: bool,
    pub volume: f32,
    pub playlist_enabled: bool,
    pub playlist_len: usize,
    #[serde(default)]
    pub memory_mb: f32,
    #[serde(default)]
    pub cpu_percent: f32,
    #[serde(default)]
    pub cpu_temp_c: Option<f32>,
    #[serde(default)]
    pub render_scale: f32,
    #[serde(default)]
    pub playback_speed: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum IpcResponse {
    Ok { message: String },
    Status { data: DaemonStatus },
    Config { config: Config },
    Error { message: String },
}

pub struct IpcClient {
    path: PathBuf,
}

impl Default for IpcClient {
    fn default() -> Self {
        Self::new(socket_path())
    }
}

impl IpcClient {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub async fn send(&self, request: &IpcRequest) -> Result<IpcResponse> {
        let mut stream = UnixStream::connect(&self.path).await.with_context(|| {
            format!(
                "Could not connect to lumerustd at {}. Is lumerustd running?",
                self.path.display()
            )
        })?;

        let mut payload = serde_json::to_string(request)?;
        payload.push('\n');
        stream.write_all(payload.as_bytes()).await?;
        stream.flush().await?;

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).await?;

        let response: IpcResponse =
            serde_json::from_str(line.trim()).context("Invalid IPC response from lumerustd")?;
        Ok(response)
    }
}
