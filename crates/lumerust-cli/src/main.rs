use anyhow::{Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use lumerust_core::shaders::builtin_shaders;
use lumerust_core::{
    BuiltinShader, IpcClient, IpcRequest, IpcResponse, ScaleMode, WallpaperSource,
};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "lumerust",
    version,
    about = "Control the LumeRust live wallpaper daemon"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Copy, Clone, ValueEnum)]
enum CliScale {
    Fill,
    Fit,
    Stretch,
    Center,
}

impl From<CliScale> for ScaleMode {
    fn from(value: CliScale) -> Self {
        match value {
            CliScale::Fill => ScaleMode::Fill,
            CliScale::Fit => ScaleMode::Fit,
            CliScale::Stretch => ScaleMode::Stretch,
            CliScale::Center => ScaleMode::Center,
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Set a video, image, GIF, or custom WGSL shader as wallpaper
    Set {
        path: PathBuf,
        #[arg(short, long)]
        monitor: Option<String>,
    },
    /// Activate a built-in GPU shader (or 'list' to see available shaders)
    Shader {
        name: String,
        #[arg(short, long)]
        monitor: Option<String>,
    },
    /// Pause live wallpaper rendering
    Pause,
    /// Resume live wallpaper rendering
    Resume,
    /// Toggle pause/resume
    Toggle,
    /// Set video wallpaper volume (0-100) and optional mute state
    Volume {
        level: u8,
        #[arg(long)]
        mute: bool,
        #[arg(long)]
        unmute: bool,
    },
    /// Set target FPS cap (5-144)
    Fps { fps: u32 },
    /// Set scaling mode (fill, fit, stretch, center)
    Scale { mode: CliScale },
    /// Manage wallpaper playlist auto-rotation
    Playlist {
        #[command(subcommand)]
        action: PlaylistCmd,
    },
    /// Show daemon status
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Stop the running lumerustd daemon
    Stop,
}

#[derive(Subcommand)]
enum PlaylistCmd {
    Next,
    Prev,
    Enable,
    Disable,
    Add { path: PathBuf },
    Clear,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Command::Shader { ref name, .. } = cli.command
        && name.eq_ignore_ascii_case("list")
    {
        println!("Built-in WGSL Shaders:");
        for info in builtin_shaders() {
            println!("  {:<14} - {} ({})", info.shader.slug(), info.name, info.description);
        }
        return Ok(());
    }

    let client = IpcClient::default();
    let request = match cli.command {
        Command::Set { path, monitor } => {
            let abs = std::fs::canonicalize(&path).unwrap_or(path);
            let source = WallpaperSource::from_path(&abs)?;
            IpcRequest::SetWallpaper { source, monitor }
        }
        Command::Shader { name, monitor } => {
            let Some(shader) = BuiltinShader::from_slug(&name) else {
                bail!("Unknown shader '{name}'. Run `lumerust shader list` to see built-in shaders.");
            };
            IpcRequest::SetShader { shader, monitor }
        }
        Command::Pause => IpcRequest::Pause,
        Command::Resume => IpcRequest::Resume,
        Command::Toggle => IpcRequest::TogglePause,
        Command::Volume { level, mute, unmute } => {
            let muted = if mute {
                Some(true)
            } else if unmute {
                Some(false)
            } else {
                None
            };
            IpcRequest::SetVolume {
                volume: (level.min(100) as f32) / 100.0,
                muted,
            }
        }
        Command::Fps { fps } => IpcRequest::SetFps { fps },
        Command::Scale { mode } => IpcRequest::SetScale { scale: mode.into() },
        Command::Playlist { action } => match action {
            PlaylistCmd::Next => IpcRequest::PlaylistNext,
            PlaylistCmd::Prev => IpcRequest::PlaylistPrev,
            PlaylistCmd::Enable => IpcRequest::PlaylistSetEnabled { enabled: true },
            PlaylistCmd::Disable => IpcRequest::PlaylistSetEnabled { enabled: false },
            PlaylistCmd::Add { path } => {
                let abs = std::fs::canonicalize(&path).unwrap_or(path);
                let source = WallpaperSource::from_path(&abs)?;
                IpcRequest::PlaylistAdd { source }
            }
            PlaylistCmd::Clear => IpcRequest::PlaylistClear,
        },
        Command::Status { json } => {
            let resp = client.send(&IpcRequest::Status).await?;
            match resp {
                IpcResponse::Status { data } => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&data)?);
                    } else {
                        println!("LumeRust Daemon : {}", if data.running { "running" } else { "stopped" });
                        println!("Backend         : {}", data.backend);
                        println!("Wallpaper       : {}", data.active_wallpaper.label());
                        println!(
                            "State           : {}{}",
                            if data.paused { "paused" } else { "playing" },
                            data.pause_reason
                                .as_deref()
                                .map(|r| format!(" ({r})"))
                                .unwrap_or_default()
                        );
                        println!("FPS Cap         : {}", data.fps_cap);
                        println!(
                            "Audio           : {}",
                            if data.muted {
                                "muted".to_string()
                            } else {
                                format!("{}%", (data.volume * 100.0).round() as u32)
                            }
                        );
                        println!(
                            "Playlist        : {} ({} items)",
                            if data.playlist_enabled { "enabled" } else { "disabled" },
                            data.playlist_len
                        );
                        println!("Monitors        : {}", data.monitors.join(", "));
                    }
                    return Ok(());
                }
                IpcResponse::Error { message } => bail!(message),
                other => {
                    println!("{other:?}");
                    return Ok(());
                }
            }
        }
        Command::Stop => IpcRequest::Shutdown,
    };

    match client.send(&request).await? {
        IpcResponse::Ok { message } => println!("{message}"),
        IpcResponse::Error { message } => bail!(message),
        other => println!("{other:?}"),
    }
    Ok(())
}
