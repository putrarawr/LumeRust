mod tray;

use iced::widget::{
    button, column, container, horizontal_rule, row, scrollable, slider, text, text_input, toggler,
};
use iced::{Alignment, Element, Length, Task, Theme};
use lumerust_core::shaders::builtin_shaders;
use lumerust_core::{
    BuiltinShader, Config, DaemonStatus, IpcClient, IpcRequest, IpcResponse, ScaleMode,
    WallpaperSource,
};
use std::path::PathBuf;

fn main() -> iced::Result {
    tray::spawn_tray();

    iced::application("LumeRust — Live Wallpaper Engine", LumeUi::update, LumeUi::view)
        .theme(|_| Theme::TokyoNightStorm)
        .window_size((780.0, 680.0))
        .run_with(LumeUi::new)
}

#[derive(Debug, Clone)]
enum Message {
    Refresh,
    StatusLoaded(Result<DaemonStatus, String>),
    ConfigLoaded(Result<Config, String>),
    ActionResult(Result<String, String>),
    ApplyShader(BuiltinShader),
    PathInputChanged(String),
    ApplyPath,
    AddPathToPlaylist,
    TogglePause,
    StartDaemon,
    SetFps(u32),
    SetScale(ScaleMode),
    ToggleMute(bool),
    SetVolume(f32),
    ToggleSmartPauseFullscreen(bool),
    ToggleSmartPauseMaximized(bool),
    ToggleSmartPauseBattery(bool),
    ToggleSmartPausePowerSaver(bool),
    ToggleSmartPauseLock(bool),
    ToggleAutoMuteOther(bool),
    TogglePlaylist(bool),
    PlaylistNext,
    PlaylistPrev,
    PlaylistClear,
}

struct LumeUi {
    status: Option<DaemonStatus>,
    config: Config,
    path_input: String,
    feedback: String,
}

impl LumeUi {
    fn new() -> (Self, Task<Message>) {
        let config = Config::load_default().unwrap_or_default();
        let app = Self {
            status: None,
            config,
            path_input: String::new(),
            feedback: "Connecting to lumerustd...".to_string(),
        };
        let task = Task::batch([
            Task::perform(fetch_status(), Message::StatusLoaded),
            Task::perform(fetch_config(), Message::ConfigLoaded),
        ]);
        (app, task)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Refresh => Task::batch([
                Task::perform(fetch_status(), Message::StatusLoaded),
                Task::perform(fetch_config(), Message::ConfigLoaded),
            ]),
            Message::StatusLoaded(res) => {
                match res {
                    Ok(status) => {
                        self.feedback = format!("Connected ({})", status.backend);
                        self.status = Some(status);
                    }
                    Err(err) => {
                        self.status = None;
                        self.feedback = format!("Daemon offline: {err}");
                    }
                }
                Task::none()
            }
            Message::ConfigLoaded(Ok(cfg)) => {
                self.config = cfg;
                Task::none()
            }
            Message::ConfigLoaded(Err(_)) => Task::none(),
            Message::ActionResult(res) => {
                self.feedback = match res {
                    Ok(msg) => msg,
                    Err(err) => format!("Error: {err}"),
                };
                Task::perform(fetch_status(), Message::StatusLoaded)
            }
            Message::ApplyShader(shader) => Task::perform(
                send_req(IpcRequest::SetShader {
                    shader,
                    monitor: None,
                }),
                Message::ActionResult,
            ),
            Message::PathInputChanged(val) => {
                self.path_input = val;
                Task::none()
            }
            Message::ApplyPath => {
                let path = PathBuf::from(self.path_input.trim());
                match WallpaperSource::from_path(&path) {
                    Ok(source) => Task::perform(
                        send_req(IpcRequest::SetWallpaper {
                            source,
                            monitor: None,
                        }),
                        Message::ActionResult,
                    ),
                    Err(err) => {
                        self.feedback = err.to_string();
                        Task::none()
                    }
                }
            }
            Message::AddPathToPlaylist => {
                let path = PathBuf::from(self.path_input.trim());
                match WallpaperSource::from_path(&path) {
                    Ok(source) => Task::perform(
                        send_req(IpcRequest::PlaylistAdd { source }),
                        Message::ActionResult,
                    ),
                    Err(err) => {
                        self.feedback = err.to_string();
                        Task::none()
                    }
                }
            }
            Message::TogglePause => {
                Task::perform(send_req(IpcRequest::TogglePause), Message::ActionResult)
            }
            Message::StartDaemon => {
                let _ = std::process::Command::new("lumerustd").spawn();
                self.feedback = "Starting lumerustd...".to_string();
                Task::perform(
                    async {
                        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                        fetch_status().await
                    },
                    Message::StatusLoaded,
                )
            }
            Message::SetFps(fps) => {
                self.config.performance.fps_cap = fps;
                Task::perform(send_req(IpcRequest::SetFps { fps }), Message::ActionResult)
            }
            Message::SetScale(scale) => {
                self.config.performance.scale_mode = scale;
                Task::perform(
                    send_req(IpcRequest::SetScale { scale }),
                    Message::ActionResult,
                )
            }
            Message::ToggleMute(muted) => {
                self.config.audio.muted = muted;
                Task::perform(
                    send_req(IpcRequest::SetVolume {
                        volume: self.config.audio.volume,
                        muted: Some(muted),
                    }),
                    Message::ActionResult,
                )
            }
            Message::SetVolume(vol) => {
                self.config.audio.volume = vol;
                Task::perform(
                    send_req(IpcRequest::SetVolume {
                        volume: vol,
                        muted: None,
                    }),
                    Message::ActionResult,
                )
            }
            Message::ToggleSmartPauseFullscreen(v) => {
                self.config.smart_pause.pause_on_fullscreen = v;
                self.push_config()
            }
            Message::ToggleSmartPauseMaximized(v) => {
                self.config.smart_pause.pause_on_maximized = v;
                self.push_config()
            }
            Message::ToggleSmartPauseBattery(v) => {
                self.config.smart_pause.pause_on_battery = v;
                self.push_config()
            }
            Message::ToggleSmartPausePowerSaver(v) => {
                self.config.smart_pause.pause_on_power_saver = v;
                self.push_config()
            }
            Message::ToggleSmartPauseLock(v) => {
                self.config.smart_pause.pause_on_screen_lock = v;
                self.push_config()
            }
            Message::ToggleAutoMuteOther(v) => {
                self.config.audio.auto_mute_on_other_audio = v;
                self.push_config()
            }
            Message::TogglePlaylist(enabled) => {
                self.config.playlist.enabled = enabled;
                Task::perform(
                    send_req(IpcRequest::PlaylistSetEnabled { enabled }),
                    Message::ActionResult,
                )
            }
            Message::PlaylistNext => {
                Task::perform(send_req(IpcRequest::PlaylistNext), Message::ActionResult)
            }
            Message::PlaylistPrev => {
                Task::perform(send_req(IpcRequest::PlaylistPrev), Message::ActionResult)
            }
            Message::PlaylistClear => {
                Task::perform(send_req(IpcRequest::PlaylistClear), Message::ActionResult)
            }
        }
    }

    fn push_config(&self) -> Task<Message> {
        let cfg = self.config.clone();
        Task::perform(
            send_req(IpcRequest::UpdateConfig { config: cfg }),
            Message::ActionResult,
        )
    }

    fn view(&self) -> Element<'_, Message> {
        let header = row![
            column![
                text("LumeRust").size(28),
                text(&self.feedback).size(13),
            ]
            .spacing(2),
            row![
                button("Refresh").on_press(Message::Refresh),
                if self.status.is_some() {
                    let label = if self.status.as_ref().is_some_and(|s| s.paused) {
                        "Resume"
                    } else {
                        "Pause"
                    };
                    button(label).on_press(Message::TogglePause)
                } else {
                    button("Start Daemon").on_press(Message::StartDaemon)
                }
            ]
            .spacing(10)
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let status_summary = if let Some(ref st) = self.status {
            text(format!(
                "Active: {}  |  Backend: {}  |  Monitors: {}  |  State: {}",
                st.active_wallpaper.label(),
                st.backend,
                st.monitors.join(", "),
                if st.paused {
                    format!(
                        "Paused ({})",
                        st.pause_reason.as_deref().unwrap_or("manual")
                    )
                } else {
                    "Playing".to_string()
                }
            ))
            .size(14)
        } else {
            text("lumerustd is not running. Click 'Start Daemon' or run `lumerustd` in terminal.")
                .size(14)
        };

        let mut shader_row = row![].spacing(12);
        for info in builtin_shaders() {
            let card = container(
                column![
                    text(info.name).size(16),
                    text(info.description).size(12),
                    button("Apply Shader").on_press(Message::ApplyShader(info.shader)),
                ]
                .spacing(8),
            )
            .padding(12)
            .width(Length::FillPortion(1));
            shader_row = shader_row.push(card);
        }

        let media_section = column![
            text("Video / Image / GIF / Custom WGSL").size(18),
            row![
                text_input(
                    "/path/to/wallpaper.mp4 (mp4, webm, mkv, gif, png, jpg, wgsl)",
                    &self.path_input,
                )
                .on_input(Message::PathInputChanged)
                .on_submit(Message::ApplyPath)
                .width(Length::Fill),
                button("Set Wallpaper").on_press(Message::ApplyPath),
                button("+ Playlist").on_press(Message::AddPathToPlaylist),
            ]
            .spacing(10),
        ]
        .spacing(8);

        let mut scale_row = row![text("Scale Mode:").size(14)]
            .spacing(8)
            .align_y(Alignment::Center);
        for mode in ScaleMode::ALL {
            scale_row = scale_row.push(button(mode.label()).on_press(Message::SetScale(*mode)));
        }

        let perf_section = column![
            text("Performance & Display").size(18),
            row![
                text(format!("FPS Cap: {} FPS", self.config.performance.fps_cap)).size(14),
                slider(15..=60, self.config.performance.fps_cap, Message::SetFps)
                    .width(Length::Fill),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            scale_row,
        ]
        .spacing(10);

        let audio_section = column![
            text("Audio").size(18),
            row![
                toggler(self.config.audio.muted)
                    .label("Mute Video Audio")
                    .on_toggle(Message::ToggleMute),
                toggler(self.config.audio.auto_mute_on_other_audio)
                    .label("Auto-Mute When Other Apps Play Audio")
                    .on_toggle(Message::ToggleAutoMuteOther),
            ]
            .spacing(20),
            row![
                text(format!(
                    "Volume: {}%",
                    (self.config.audio.volume * 100.0).round() as u32
                ))
                .size(14),
                slider(0.0..=1.0, self.config.audio.volume, Message::SetVolume)
                    .step(0.05_f32)
                    .width(Length::Fill),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(10);

        let pause_section = column![
            text("Smart Auto-Pause").size(18),
            row![
                toggler(self.config.smart_pause.pause_on_fullscreen)
                    .label("Fullscreen App")
                    .on_toggle(Message::ToggleSmartPauseFullscreen),
                toggler(self.config.smart_pause.pause_on_maximized)
                    .label("Maximized Window")
                    .on_toggle(Message::ToggleSmartPauseMaximized),
                toggler(self.config.smart_pause.pause_on_screen_lock)
                    .label("Screen Lock")
                    .on_toggle(Message::ToggleSmartPauseLock),
            ]
            .spacing(16),
            row![
                toggler(self.config.smart_pause.pause_on_battery)
                    .label("On Battery")
                    .on_toggle(Message::ToggleSmartPauseBattery),
                toggler(self.config.smart_pause.pause_on_power_saver)
                    .label("Power-Saver Mode")
                    .on_toggle(Message::ToggleSmartPausePowerSaver),
            ]
            .spacing(16),
        ]
        .spacing(10);

        let playlist_len = self.status.as_ref().map(|s| s.playlist_len).unwrap_or(0);
        let playlist_section = column![
            text(format!("Playlist ({playlist_len} items)")).size(18),
            row![
                toggler(self.config.playlist.enabled)
                    .label("Auto-Rotate")
                    .on_toggle(Message::TogglePlaylist),
                button("Prev").on_press(Message::PlaylistPrev),
                button("Next").on_press(Message::PlaylistNext),
                button("Clear").on_press(Message::PlaylistClear),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(10);

        let content = column![
            header,
            status_summary,
            horizontal_rule(1),
            text("Built-in Starter Shaders (WGSL)").size(18),
            shader_row,
            horizontal_rule(1),
            media_section,
            horizontal_rule(1),
            perf_section,
            horizontal_rule(1),
            audio_section,
            horizontal_rule(1),
            pause_section,
            horizontal_rule(1),
            playlist_section,
        ]
        .spacing(14)
        .padding(20);

        scrollable(content).into()
    }
}

async fn fetch_status() -> Result<DaemonStatus, String> {
    match IpcClient::default().send(&IpcRequest::Status).await {
        Ok(IpcResponse::Status { data }) => Ok(data),
        Ok(IpcResponse::Error { message }) => Err(message),
        Ok(_) => Err("Unexpected response".to_string()),
        Err(err) => Err(err.to_string()),
    }
}

async fn fetch_config() -> Result<Config, String> {
    match IpcClient::default().send(&IpcRequest::GetConfig).await {
        Ok(IpcResponse::Config { config }) => Ok(config),
        Ok(IpcResponse::Error { message }) => Err(message),
        Ok(_) => Err("Unexpected response".to_string()),
        Err(err) => Err(err.to_string()),
    }
}

async fn send_req(req: IpcRequest) -> Result<String, String> {
    match IpcClient::default().send(&req).await {
        Ok(IpcResponse::Ok { message }) => Ok(message),
        Ok(IpcResponse::Error { message }) => Err(message),
        Ok(_) => Ok("Done".to_string()),
        Err(err) => Err(err.to_string()),
    }
}
