mod library;
mod theme;
mod tray;

use iced::widget::{
    Space, button, column, container, horizontal_rule, row, scrollable, slider, text, text_input,
    toggler,
};
use iced::{Alignment, Element, Length, Padding, Task};
use library::{
    LibraryItem, default_library_dirs, pick_library_folder, pick_wallpaper_file, scan_directories,
    spawn_daemon_process,
};
use lumerust_core::shaders::builtin_shaders;
use lumerust_core::{
    BuiltinShader, Config, DaemonStatus, IpcClient, IpcRequest, IpcResponse, ScaleMode,
    WallpaperKind, WallpaperSource,
};
use std::path::PathBuf;

fn main() -> iced::Result {
    tray::spawn_tray();

    iced::application("LumeRust", LumeUi::update, LumeUi::view)
        .theme(|_| theme::monochrome_theme())
        .window_size((1060.0, 720.0))
        .run_with(LumeUi::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Gallery,
    Playlist,
    DisplayAudio,
    SmartPause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MediaFilter {
    All,
    Video,
    Gif,
    Image,
    Shader,
}

impl MediaFilter {
    const ALL: &'static [MediaFilter] = &[
        MediaFilter::All,
        MediaFilter::Video,
        MediaFilter::Gif,
        MediaFilter::Image,
        MediaFilter::Shader,
    ];

    fn label(&self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Video => "Video",
            Self::Gif => "GIF",
            Self::Image => "Image",
            Self::Shader => "Shader",
        }
    }

    fn matches(&self, kind: WallpaperKind) -> bool {
        match self {
            Self::All => true,
            Self::Video => kind == WallpaperKind::Video,
            Self::Gif => kind == WallpaperKind::Gif,
            Self::Image => kind == WallpaperKind::Image,
            Self::Shader => {
                kind == WallpaperKind::CustomShader || kind == WallpaperKind::BuiltinShader
            }
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    SelectTab(NavTab),
    Refresh,
    StatusLoaded(Result<DaemonStatus, String>),
    ConfigLoaded(Result<Config, String>),
    ActionResult(Result<String, String>),
    ApplyShader(BuiltinShader),
    AddShaderToPlaylist(BuiltinShader),
    ApplySource(WallpaperSource),
    AddSourceToPlaylist(WallpaperSource),
    BrowseFile,
    FilePicked(Option<PathBuf>),
    BrowseFolder,
    FolderPicked(Option<PathBuf>),
    SearchChanged(String),
    FilterChanged(MediaFilter),
    SelectMonitor(Option<String>),
    TogglePause,
    StartDaemon,
    StopDaemon,
    SetFps(u32),
    SetFadeMs(u32),
    SetScale(ScaleMode),
    ToggleHwDecode(bool),
    ToggleMute(bool),
    SetVolume(f32),
    ToggleAutoMuteOther(bool),
    ToggleSmartPauseFullscreen(bool),
    ToggleSmartPauseMaximized(bool),
    ToggleSmartPauseBattery(bool),
    ToggleSmartPausePowerSaver(bool),
    ToggleSmartPauseLock(bool),
    TogglePlaylist(bool),
    ToggleShuffle(bool),
    SetPlaylistInterval(u64),
    PlaylistNext,
    PlaylistPrev,
    PlaylistClear,
    PlaylistRemoveAt(usize),
}

struct LumeUi {
    active_tab: NavTab,
    status: Option<DaemonStatus>,
    config: Config,
    library_dirs: Vec<PathBuf>,
    library_items: Vec<LibraryItem>,
    search_query: String,
    media_filter: MediaFilter,
    target_monitor: Option<String>,
    toast: Option<String>,
}

impl LumeUi {
    fn new() -> (Self, Task<Message>) {
        let config = Config::load_default().unwrap_or_default();
        let library_dirs = default_library_dirs();
        let library_items = scan_directories(&library_dirs);

        let app = Self {
            active_tab: NavTab::Gallery,
            status: None,
            config,
            library_dirs,
            library_items,
            search_query: String::new(),
            media_filter: MediaFilter::All,
            target_monitor: None,
            toast: None,
        };

        let task = Task::batch([
            Task::perform(fetch_status(), Message::StatusLoaded),
            Task::perform(fetch_config(), Message::ConfigLoaded),
        ]);
        (app, task)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                Task::none()
            }
            Message::Refresh => {
                self.library_items = scan_directories(&self.library_dirs);
                Task::batch([
                    Task::perform(fetch_status(), Message::StatusLoaded),
                    Task::perform(fetch_config(), Message::ConfigLoaded),
                ])
            }
            Message::StatusLoaded(res) => {
                match res {
                    Ok(status) => {
                        self.status = Some(status);
                    }
                    Err(_) => {
                        self.status = None;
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
                self.toast = Some(match res {
                    Ok(msg) => msg,
                    Err(err) => err,
                });
                Task::batch([
                    Task::perform(fetch_status(), Message::StatusLoaded),
                    Task::perform(fetch_config(), Message::ConfigLoaded),
                ])
            }
            Message::ApplyShader(shader) => {
                let monitor = self.target_monitor.clone();
                Task::perform(
                    send_req(IpcRequest::SetShader { shader, monitor }),
                    Message::ActionResult,
                )
            }
            Message::AddShaderToPlaylist(shader) => Task::perform(
                send_req(IpcRequest::PlaylistAdd {
                    source: WallpaperSource::BuiltinShader { shader },
                }),
                Message::ActionResult,
            ),
            Message::ApplySource(source) => {
                let monitor = self.target_monitor.clone();
                Task::perform(
                    send_req(IpcRequest::SetWallpaper { source, monitor }),
                    Message::ActionResult,
                )
            }
            Message::AddSourceToPlaylist(source) => Task::perform(
                send_req(IpcRequest::PlaylistAdd { source }),
                Message::ActionResult,
            ),
            Message::BrowseFile => Task::perform(pick_wallpaper_file(), Message::FilePicked),
            Message::FilePicked(Some(path)) => match WallpaperSource::from_path(&path) {
                Ok(source) => {
                    let monitor = self.target_monitor.clone();
                    Task::perform(
                        send_req(IpcRequest::SetWallpaper { source, monitor }),
                        Message::ActionResult,
                    )
                }
                Err(err) => {
                    self.toast = Some(err.to_string());
                    Task::none()
                }
            },
            Message::FilePicked(None) => Task::none(),
            Message::BrowseFolder => Task::perform(pick_library_folder(), Message::FolderPicked),
            Message::FolderPicked(Some(dir)) => {
                if !self.library_dirs.contains(&dir) {
                    self.library_dirs.insert(0, dir.clone());
                }
                self.library_items = scan_directories(&self.library_dirs);
                self.toast = Some(format!(
                    "Scanned {} ({} items found)",
                    dir.display(),
                    self.library_items.len()
                ));
                Task::none()
            }
            Message::FolderPicked(None) => Task::none(),
            Message::SearchChanged(q) => {
                self.search_query = q;
                Task::none()
            }
            Message::FilterChanged(f) => {
                self.media_filter = f;
                Task::none()
            }
            Message::SelectMonitor(mon) => {
                self.target_monitor = mon;
                Task::none()
            }
            Message::TogglePause => {
                Task::perform(send_req(IpcRequest::TogglePause), Message::ActionResult)
            }
            Message::StartDaemon => {
                match spawn_daemon_process() {
                    Ok(()) => {
                        self.toast = Some("Starting lumerustd...".to_string());
                    }
                    Err(err) => {
                        self.toast = Some(err);
                    }
                }
                Task::perform(
                    async {
                        tokio::time::sleep(std::time::Duration::from_millis(750)).await;
                        fetch_status().await
                    },
                    Message::StatusLoaded,
                )
            }
            Message::StopDaemon => {
                Task::perform(send_req(IpcRequest::Shutdown), Message::ActionResult)
            }
            Message::SetFps(fps) => {
                self.config.performance.fps_cap = fps;
                Task::perform(send_req(IpcRequest::SetFps { fps }), Message::ActionResult)
            }
            Message::SetFadeMs(ms) => {
                self.config.performance.fade_duration_ms = ms;
                self.push_config()
            }
            Message::SetScale(scale) => {
                self.config.performance.scale_mode = scale;
                Task::perform(
                    send_req(IpcRequest::SetScale { scale }),
                    Message::ActionResult,
                )
            }
            Message::ToggleHwDecode(v) => {
                self.config.performance.hardware_decode = v;
                self.push_config()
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
            Message::ToggleAutoMuteOther(v) => {
                self.config.audio.auto_mute_on_other_audio = v;
                self.push_config()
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
            Message::TogglePlaylist(enabled) => {
                self.config.playlist.enabled = enabled;
                Task::perform(
                    send_req(IpcRequest::PlaylistSetEnabled { enabled }),
                    Message::ActionResult,
                )
            }
            Message::ToggleShuffle(shuffle) => {
                self.config.playlist.shuffle = shuffle;
                self.push_config()
            }
            Message::SetPlaylistInterval(mins) => {
                self.config.playlist.interval_minutes = mins;
                self.push_config()
            }
            Message::PlaylistNext => {
                Task::perform(send_req(IpcRequest::PlaylistNext), Message::ActionResult)
            }
            Message::PlaylistPrev => {
                Task::perform(send_req(IpcRequest::PlaylistPrev), Message::ActionResult)
            }
            Message::PlaylistClear => {
                self.config.playlist.items.clear();
                Task::perform(send_req(IpcRequest::PlaylistClear), Message::ActionResult)
            }
            Message::PlaylistRemoveAt(idx) => {
                if idx < self.config.playlist.items.len() {
                    self.config.playlist.items.remove(idx);
                    self.push_config()
                } else {
                    Task::none()
                }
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
        let sidebar = self.view_sidebar();
        let main_pane = self.view_main();

        row![sidebar, main_pane]
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let brand = row![
            text("LumeRust").size(22).color(theme::TEXT_PRIMARY),
            Space::with_width(Length::Fill),
            container(text("v0.1").size(11).color(theme::TEXT_SECONDARY))
                .padding([3, 8])
                .style(theme::pill_badge_style),
        ]
        .align_y(Alignment::Center);

        let nav_items = column![
            self.nav_btn("Gallery", NavTab::Gallery),
            self.nav_btn("Playlist", NavTab::Playlist),
            self.nav_btn("Display & Audio", NavTab::DisplayAudio),
            self.nav_btn("Smart Pause", NavTab::SmartPause),
        ]
        .spacing(6);

        let daemon_card = if let Some(ref st) = self.status {
            let state_text = if st.paused {
                format!("Paused ({})", st.pause_reason.as_deref().unwrap_or("manual"))
            } else {
                format!("Live  ·  {} FPS", st.fps_cap)
            };
            container(
                column![
                    row![
                        text("●").size(10).color(theme::ACCENT_WHITE),
                        text("DAEMON ONLINE").size(11).color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    text(st.active_wallpaper.label())
                        .size(13)
                        .color(theme::TEXT_PRIMARY),
                    text(state_text).size(11).color(theme::TEXT_SECONDARY),
                    text(&st.backend).size(11).color(theme::TEXT_MUTED),
                    Space::with_height(4),
                    button(
                        text(if st.paused { "Resume" } else { "Pause" })
                            .size(13)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center)
                    )
                    .width(Length::Fill)
                    .padding([8, 12])
                    .style(theme::primary_button)
                    .on_press(Message::TogglePause),
                    button(
                        text("Stop Daemon")
                            .size(12)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center)
                    )
                    .width(Length::Fill)
                    .padding([6, 12])
                    .style(theme::secondary_button)
                    .on_press(Message::StopDaemon),
                ]
                .spacing(6),
            )
            .padding(14)
            .width(Length::Fill)
            .style(theme::card_style)
        } else {
            container(
                column![
                    row![
                        text("○").size(10).color(theme::TEXT_MUTED),
                        text("DAEMON OFFLINE").size(11).color(theme::TEXT_SECONDARY),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    text("Start lumerustd to render live wallpapers.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    Space::with_height(4),
                    button(
                        text("Start Daemon")
                            .size(13)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center)
                    )
                    .width(Length::Fill)
                    .padding([9, 12])
                    .style(theme::primary_button)
                    .on_press(Message::StartDaemon),
                ]
                .spacing(8),
            )
            .padding(14)
            .width(Length::Fill)
            .style(theme::card_style)
        };

        container(
            column![
                brand,
                Space::with_height(18),
                nav_items,
                Space::with_height(Length::Fill),
                daemon_card,
            ]
            .height(Length::Fill),
        )
        .width(236)
        .height(Length::Fill)
        .padding(16)
        .style(theme::sidebar_style)
        .into()
    }

    fn nav_btn(&self, label: &'static str, tab: NavTab) -> Element<'_, Message> {
        let active = self.active_tab == tab;
        button(text(label).size(14))
            .width(Length::Fill)
            .padding([10, 14])
            .style(theme::nav_button(active))
            .on_press(Message::SelectTab(tab))
            .into()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let page_title = match self.active_tab {
            NavTab::Gallery => "Wallpaper Gallery",
            NavTab::Playlist => "Playlist & Rotation",
            NavTab::DisplayAudio => "Display & Audio",
            NavTab::SmartPause => "Smart Auto-Pause & Monitors",
        };

        let top_bar = row![
            column![
                text(page_title).size(24).color(theme::TEXT_PRIMARY),
                text(match self.target_monitor {
                    Some(ref m) => format!("Target Monitor: {m}"),
                    None => "Target: All Monitors".to_string(),
                })
                .size(12)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            button(text("Browse File").size(13))
                .padding([8, 14])
                .style(theme::primary_button)
                .on_press(Message::BrowseFile),
            button(text("Add Folder").size(13))
                .padding([8, 14])
                .style(theme::secondary_button)
                .on_press(Message::BrowseFolder),
            button(text("Refresh").size(13))
                .padding([8, 14])
                .style(theme::secondary_button)
                .on_press(Message::Refresh),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut body = column![top_bar].spacing(18);

        if let Some(ref msg) = self.toast {
            body = body.push(
                container(text(msg).size(12).color(theme::TEXT_PRIMARY))
                    .padding([8, 14])
                    .width(Length::Fill)
                    .style(theme::toast_style),
            );
        }

        let content: Element<'_, Message> = match self.active_tab {
            NavTab::Gallery => self.view_gallery(),
            NavTab::Playlist => self.view_playlist(),
            NavTab::DisplayAudio => self.view_display_audio(),
            NavTab::SmartPause => self.view_smart_pause(),
        };

        body = body.push(content);

        container(
            scrollable(body.padding(Padding::from([24, 28])))
                .style(theme::mono_scrollable)
                .height(Length::Fill)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_gallery(&self) -> Element<'_, Message> {
        let active_wp = self.status.as_ref().map(|s| &s.active_wallpaper);

        let mut shader_cards = row![].spacing(14);
        let swatch_tones = [0.16_f32, 0.12_f32, 0.20_f32];
        for (idx, info) in builtin_shaders().iter().enumerate() {
            let is_active = matches!(
                active_wp,
                Some(WallpaperSource::BuiltinShader { shader }) if *shader == info.shader
            );

            let preview = container(
                row![
                    container(text("WGSL").size(10).color(theme::TEXT_SECONDARY))
                        .padding([3, 7])
                        .style(theme::pill_badge_style),
                    Space::with_width(Length::Fill),
                    if is_active {
                        text("ACTIVE").size(10).color(theme::ACCENT_WHITE)
                    } else {
                        text("GPU").size(10).color(theme::TEXT_MUTED)
                    },
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(68)
            .padding(10)
            .style(theme::preview_swatch_style(swatch_tones[idx % 3]));

            let card = container(
                column![
                    preview,
                    text(info.name).size(15).color(theme::TEXT_PRIMARY),
                    text(info.description).size(12).color(theme::TEXT_SECONDARY),
                    Space::with_height(4),
                    row![
                        button(
                            text(if is_active { "Active" } else { "Apply" })
                                .size(12)
                                .width(Length::Fill)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .width(Length::Fill)
                        .padding([7, 10])
                        .style(theme::primary_button)
                        .on_press(Message::ApplyShader(info.shader)),
                        button(text("+ Queue").size(12))
                            .padding([7, 10])
                            .style(theme::secondary_button)
                            .on_press(Message::AddShaderToPlaylist(info.shader)),
                    ]
                    .spacing(8),
                ]
                .spacing(8),
            )
            .padding(14)
            .width(Length::FillPortion(1))
            .style(if is_active {
                theme::card_active_style
            } else {
                theme::card_style
            });

            shader_cards = shader_cards.push(card);
        }

        let mut filter_pills = row![].spacing(6);
        for f in MediaFilter::ALL {
            filter_pills = filter_pills.push(
                button(text(f.label()).size(12))
                    .padding([6, 12])
                    .style(theme::chip_button(self.media_filter == *f))
                    .on_press(Message::FilterChanged(*f)),
            );
        }

        let library_toolbar = row![
            text_input(
                "Search local videos, GIFs, images, shaders...",
                &self.search_query
            )
            .on_input(Message::SearchChanged)
            .padding([9, 14])
            .style(theme::mono_input)
            .width(Length::Fill),
            filter_pills,
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let query = self.search_query.trim().to_ascii_lowercase();
        let filtered: Vec<&LibraryItem> = self
            .library_items
            .iter()
            .filter(|item| {
                self.media_filter.matches(item.kind())
                    && (query.is_empty() || item.name.to_ascii_lowercase().contains(&query))
            })
            .collect();

        let library_grid: Element<'_, Message> = if filtered.is_empty() {
            container(
                column![
                    text("No local media found in scanned folders.")
                        .size(14)
                        .color(theme::TEXT_SECONDARY),
                    text("Click 'Browse File' to pick any MP4/WebM/GIF/PNG/WGSL or 'Add Folder' to scan a wallpaper directory.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(6)
                .align_x(Alignment::Center),
            )
            .padding(32)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .style(theme::card_style)
            .into()
        } else {
            let mut rows_col = column![].spacing(12);
            for chunk in filtered.chunks(3) {
                let mut r = row![].spacing(12);
                for item in chunk {
                    let is_active = active_wp.is_some_and(|w| *w == item.source);
                    let card = container(
                        column![
                            row![
                                container(text(&item.ext).size(10).color(theme::TEXT_PRIMARY))
                                    .padding([3, 7])
                                    .style(theme::pill_badge_style),
                                Space::with_width(Length::Fill),
                                text(&item.size_label).size(11).color(theme::TEXT_MUTED),
                            ]
                            .align_y(Alignment::Center),
                            text(&item.name).size(13).color(theme::TEXT_PRIMARY),
                            Space::with_height(4),
                            row![
                                button(
                                    text("Apply")
                                        .size(12)
                                        .width(Length::Fill)
                                        .align_x(iced::alignment::Horizontal::Center)
                                )
                                .width(Length::Fill)
                                .padding([6, 10])
                                .style(theme::primary_button)
                                .on_press(Message::ApplySource(item.source.clone())),
                                button(text("+").size(12))
                                    .padding([6, 10])
                                    .style(theme::secondary_button)
                                    .on_press(Message::AddSourceToPlaylist(item.source.clone())),
                            ]
                            .spacing(6),
                        ]
                        .spacing(8),
                    )
                    .padding(14)
                    .width(Length::FillPortion(1))
                    .style(if is_active {
                        theme::card_active_style
                    } else {
                        theme::card_style
                    });
                    r = r.push(card);
                }
                for _ in chunk.len()..3 {
                    r = r.push(Space::with_width(Length::FillPortion(1)));
                }
                rows_col = rows_col.push(r);
            }
            rows_col.into()
        };

        column![
            text("Built-in GPU Shaders")
                .size(15)
                .color(theme::TEXT_SECONDARY),
            shader_cards,
            Space::with_height(6),
            row![
                text(format!("Local Library ({})", filtered.len()))
                    .size(15)
                    .color(theme::TEXT_SECONDARY),
                Space::with_width(Length::Fill),
                text(format!("{} folder(s) indexed", self.library_dirs.len()))
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .align_y(Alignment::Center),
            library_toolbar,
            library_grid,
        ]
        .spacing(12)
        .into()
    }

    fn view_playlist(&self) -> Element<'_, Message> {
        let intervals = [5u64, 15, 30, 60];
        let mut interval_row = row![text("Interval:").size(13).color(theme::TEXT_SECONDARY)]
            .spacing(8)
            .align_y(Alignment::Center);
        for mins in intervals {
            interval_row = interval_row.push(
                button(text(format!("{mins}m")).size(12))
                    .padding([6, 12])
                    .style(theme::chip_button(
                        self.config.playlist.interval_minutes == mins,
                    ))
                    .on_press(Message::SetPlaylistInterval(mins)),
            );
        }

        let controls = container(
            column![
                row![
                    toggler(self.config.playlist.enabled)
                        .label("Auto-Rotate Playlist")
                        .style(theme::mono_toggler)
                        .on_toggle(Message::TogglePlaylist),
                    Space::with_width(24),
                    toggler(self.config.playlist.shuffle)
                        .label("Shuffle Order")
                        .style(theme::mono_toggler)
                        .on_toggle(Message::ToggleShuffle),
                ]
                .align_y(Alignment::Center),
                interval_row,
                row![
                    button(text("Previous").size(13))
                        .padding([8, 16])
                        .style(theme::secondary_button)
                        .on_press(Message::PlaylistPrev),
                    button(text("Next").size(13))
                        .padding([8, 16])
                        .style(theme::primary_button)
                        .on_press(Message::PlaylistNext),
                    Space::with_width(Length::Fill),
                    button(text("Clear Queue").size(13))
                        .padding([8, 16])
                        .style(theme::secondary_button)
                        .on_press(Message::PlaylistClear),
                ]
                .spacing(10),
            ]
            .spacing(14),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        let mut list = column![].spacing(8);
        if self.config.playlist.items.is_empty() {
            list = list.push(
                container(
                    text("Your playlist is empty. Add items from the Gallery tab using '+ Queue' or '+'.")
                        .size(13)
                        .color(theme::TEXT_MUTED),
                )
                .padding(24)
                .width(Length::Fill)
                .style(theme::card_style),
            );
        } else {
            for (idx, item) in self.config.playlist.items.iter().enumerate() {
                list = list.push(
                    container(
                        row![
                            text(format!("{:02}", idx + 1))
                                .size(12)
                                .color(theme::TEXT_MUTED),
                            text(item.label()).size(14).color(theme::TEXT_PRIMARY),
                            Space::with_width(Length::Fill),
                            button(text("Play").size(12))
                                .padding([5, 12])
                                .style(theme::primary_button)
                                .on_press(Message::ApplySource(item.clone())),
                            button(text("Remove").size(12))
                                .padding([5, 12])
                                .style(theme::secondary_button)
                                .on_press(Message::PlaylistRemoveAt(idx)),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 14])
                    .width(Length::Fill)
                    .style(theme::card_style),
                );
            }
        }

        column![controls, list].spacing(14).into()
    }

    fn view_display_audio(&self) -> Element<'_, Message> {
        let mut fps_presets = row![text("Presets:").size(12).color(theme::TEXT_MUTED)]
            .spacing(8)
            .align_y(Alignment::Center);
        for fps in [24u32, 30, 60] {
            fps_presets = fps_presets.push(
                button(text(format!("{fps} FPS")).size(12))
                    .padding([6, 12])
                    .style(theme::chip_button(self.config.performance.fps_cap == fps))
                    .on_press(Message::SetFps(fps)),
            );
        }

        let mut scale_pills = row![].spacing(8);
        for mode in ScaleMode::ALL {
            scale_pills = scale_pills.push(
                button(text(mode.label()).size(12))
                    .padding([7, 14])
                    .style(theme::chip_button(
                        self.config.performance.scale_mode == *mode,
                    ))
                    .on_press(Message::SetScale(*mode)),
            );
        }

        let perf_card = container(
            column![
                text("Performance & Rendering")
                    .size(16)
                    .color(theme::TEXT_PRIMARY),
                row![
                    text(format!("Frame Rate Cap: {} FPS", self.config.performance.fps_cap))
                        .size(13)
                        .color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    fps_presets,
                ]
                .align_y(Alignment::Center),
                slider(15..=60, self.config.performance.fps_cap, Message::SetFps)
                    .style(theme::mono_slider)
                    .width(Length::Fill),
                horizontal_rule(1),
                row![
                    text("Scaling Mode").size(13).color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    scale_pills,
                ]
                .align_y(Alignment::Center),
                horizontal_rule(1),
                row![
                    text(format!(
                        "Fade Transition: {} ms",
                        self.config.performance.fade_duration_ms
                    ))
                    .size(13)
                    .color(theme::TEXT_SECONDARY),
                    Space::with_width(16),
                    slider(
                        0..=1500,
                        self.config.performance.fade_duration_ms,
                        Message::SetFadeMs
                    )
                    .step(50u32)
                    .style(theme::mono_slider)
                    .width(Length::Fill),
                ]
                .align_y(Alignment::Center),
                toggler(self.config.performance.hardware_decode)
                    .label("Prefer Hardware Video Decode (VA-API / NVDEC)")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::ToggleHwDecode),
            ]
            .spacing(14),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        let audio_card = container(
            column![
                text("Video Wallpaper Audio")
                    .size(16)
                    .color(theme::TEXT_PRIMARY),
                row![
                    toggler(self.config.audio.muted)
                        .label("Mute Audio (Recommended)")
                        .style(theme::mono_toggler)
                        .on_toggle(Message::ToggleMute),
                    Space::with_width(24),
                    toggler(self.config.audio.auto_mute_on_other_audio)
                        .label("Auto-Mute When Other Apps Play Audio")
                        .style(theme::mono_toggler)
                        .on_toggle(Message::ToggleAutoMuteOther),
                ],
                row![
                    text(format!(
                        "Volume: {}%",
                        (self.config.audio.volume * 100.0).round() as u32
                    ))
                    .size(13)
                    .color(theme::TEXT_SECONDARY),
                    Space::with_width(16),
                    slider(0.0..=1.0, self.config.audio.volume, Message::SetVolume)
                        .step(0.05_f32)
                        .style(theme::mono_slider)
                        .width(Length::Fill),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        column![perf_card, audio_card].spacing(16).into()
    }

    fn view_smart_pause(&self) -> Element<'_, Message> {
        let mut monitor_pills = row![
            button(text("All Monitors").size(12))
                .padding([7, 14])
                .style(theme::chip_button(self.target_monitor.is_none()))
                .on_press(Message::SelectMonitor(None))
        ]
        .spacing(8);

        if let Some(ref st) = self.status {
            for mon in &st.monitors {
                let selected = self.target_monitor.as_deref() == Some(mon.as_str());
                monitor_pills = monitor_pills.push(
                    button(text(mon).size(12))
                        .padding([7, 14])
                        .style(theme::chip_button(selected))
                        .on_press(Message::SelectMonitor(Some(mon.clone()))),
                );
            }
        }

        let monitor_card = container(
            column![
                text("Multi-Monitor Target")
                    .size(16)
                    .color(theme::TEXT_PRIMARY),
                text("Choose whether new wallpapers apply to every display or a specific monitor.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
                monitor_pills,
            ]
            .spacing(10),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        let rules_card = container(
            column![
                text("Smart Auto-Pause Rules")
                    .size(16)
                    .color(theme::TEXT_PRIMARY),
                text("Automatically halts GPU & video decoding to keep CPU/GPU usage near 0%.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
                Space::with_height(4),
                toggler(self.config.smart_pause.pause_on_fullscreen)
                    .label("Pause when any application is Fullscreen")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::ToggleSmartPauseFullscreen),
                toggler(self.config.smart_pause.pause_on_maximized)
                    .label("Pause when a window is Maximized")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::ToggleSmartPauseMaximized),
                toggler(self.config.smart_pause.pause_on_screen_lock)
                    .label("Pause when Screen is Locked")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::ToggleSmartPauseLock),
                toggler(self.config.smart_pause.pause_on_battery)
                    .label("Pause while running on Laptop Battery (UPower)")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::ToggleSmartPauseBattery),
                toggler(self.config.smart_pause.pause_on_power_saver)
                    .label("Pause in Power-Saver Profile")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::ToggleSmartPausePowerSaver),
            ]
            .spacing(12),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        column![monitor_card, rules_card].spacing(16).into()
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
