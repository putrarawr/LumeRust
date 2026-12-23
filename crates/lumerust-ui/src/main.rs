mod library;
mod theme;
mod thumbs;
mod tray;
mod updater;

use iced::widget::{
    Space, button, column, container, horizontal_rule, image as img_widget, row, scrollable,
    slider, text, text_input, toggler,
};
use iced::{Alignment, ContentFit, Element, Length, Padding, Task, window};
use library::{
    LibraryItem, item_from_source, pick_library_folder, pick_wallpaper_files, scan_folder_once,
    spawn_daemon_process,
};
use lumerust_core::shaders::builtin_shaders;
use lumerust_core::{
    BuiltinShader, Config, DaemonStatus, IpcClient, IpcRequest, IpcResponse, ScaleMode,
    WallpaperKind, WallpaperSource,
};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use thumbs::{
    GnomeBridgeStatus, check_gnome_bridge_status, custom_shader_placeholder,
    install_gnome_bridge_extension, load_or_generate_thumbnail, restore_gnome_wallpaper,
    shader_preview_handle, source_cache_key, sync_gnome_wallpaper,
};
use updater::{
    CURRENT_VERSION, InstallKind, UpdateCheckResult, UpdateInfo, check_for_updates,
    detect_install_kind, download_and_install_update, format_mb, open_url_in_browser,
    relaunch_application,
};

const MAX_CONCURRENT_THUMBS: usize = 4;

fn main() -> iced::Result {
    tray::spawn_tray();

    // Open as a centered floating modal popup with clear top & bottom breathing room
    let (screen_w, screen_h) = primary_screen_size().unwrap_or((1366.0, 768.0));
    let win_w = (screen_w * 0.76).clamp(880.0, 1140.0);
    let win_h = (screen_h * 0.78).clamp(540.0, 720.0);

    let win_settings = window::Settings {
        size: iced::Size::new(win_w, win_h),
        position: window::Position::Centered,
        min_size: Some(iced::Size::new(820.0, 500.0)),
        icon: thumbs::app_window_icon(),
        platform_specific: window::settings::PlatformSpecific {
            application_id: "lumerust-ui".to_string(),
            ..Default::default()
        },
        ..Default::default()
    };

    iced::application("LumeRust", LumeUi::update, LumeUi::view)
        .theme(|_| theme::monochrome_theme())
        .window(win_settings)
        .run_with(LumeUi::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Overview,
    Wallpapers,
    Shaders,
    Playlist,
    Settings,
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
enum UpdateState {
    Idle,
    Checking,
    UpToDate { latest: String },
    Available(UpdateInfo),
    Installing(UpdateInfo),
    Installed(String),
    Error(String),
}

#[derive(Debug, Clone)]
enum Message {
    SelectTab(NavTab),
    Refresh,
    StatusLoaded(Result<DaemonStatus, String>),
    ConfigLoaded(Result<Config, String>),
    ActionResult(Result<String, String>),
    ThumbLoaded {
        key: String,
        handle: Option<img_widget::Handle>,
    },
    SyncGnomeBridge,
    GnomeBridgeResult(Result<String, String>),
    SyncGnomeBackdropNow,
    SystemWallpaperSynced(Result<String, String>),
    ApplyShader(BuiltinShader),
    AddShaderToPlaylist(BuiltinShader),
    ApplySource(WallpaperSource),
    AddSourceToPlaylist(WallpaperSource),
    RemoveFromLibrary(WallpaperSource),
    ImportFiles,
    FilesImported(Vec<PathBuf>),
    ImportFolder,
    FolderImported(Option<PathBuf>),
    BrowseCustomShader,
    CustomShaderPicked(Vec<PathBuf>),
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
    ToggleSyncSystemWallpaper(bool),
    DismissToast,
    CheckUpdates,
    UpdateChecked(Result<UpdateCheckResult, String>),
    StartUpdate,
    UpdateInstalled(Result<String, String>),
    OpenReleaseUrl(String),
    RestartAfterUpdate,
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
    library_items: Vec<LibraryItem>,
    shader_thumbs: HashMap<BuiltinShader, img_widget::Handle>,
    media_thumbs: HashMap<String, img_widget::Handle>,
    custom_shader_thumb: img_widget::Handle,
    pending_thumbs: VecDeque<(String, PathBuf, WallpaperKind)>,
    loading_thumbs: usize,
    bridge_status: GnomeBridgeStatus,
    install_kind: InstallKind,
    update_state: UpdateState,
    last_synced_gnome_wp: Option<WallpaperSource>,
    search_query: String,
    media_filter: MediaFilter,
    target_monitor: Option<String>,
    toast: Option<String>,
}

impl LumeUi {
    fn new() -> (Self, Task<Message>) {
        let config = Config::load_default().unwrap_or_default();
        let library_items = build_library_items(&config.library);

        let mut shader_thumbs = HashMap::new();
        for shader in BuiltinShader::ALL {
            shader_thumbs.insert(*shader, shader_preview_handle(*shader));
        }

        let bridge_status = check_gnome_bridge_status();

        let mut app = Self {
            active_tab: NavTab::Overview,
            status: None,
            config,
            library_items,
            shader_thumbs,
            media_thumbs: HashMap::new(),
            custom_shader_thumb: custom_shader_placeholder(),
            pending_thumbs: VecDeque::new(),
            loading_thumbs: 0,
            bridge_status,
            install_kind: detect_install_kind(),
            update_state: UpdateState::Idle,
            last_synced_gnome_wp: None,
            search_query: String::new(),
            media_filter: MediaFilter::All,
            target_monitor: None,
            toast: None,
        };

        app.enqueue_missing_thumbnails();
        let thumb_tasks = app.drain_thumb_tasks();

        let mut tasks = vec![
            Task::perform(fetch_status(), Message::StatusLoaded),
            Task::perform(fetch_config(), Message::ConfigLoaded),
            Task::perform(check_for_updates(), Message::UpdateChecked),
        ];
        tasks.extend(thumb_tasks);

        (app, Task::batch(tasks))
    }

    fn rebuild_library_items(&mut self) {
        self.library_items = build_library_items(&self.config.library);
        self.enqueue_missing_thumbnails();
    }

    fn enqueue_missing_thumbnails(&mut self) {
        for item in &self.library_items {
            let key = source_cache_key(&item.source);
            if self.media_thumbs.contains_key(&key) {
                continue;
            }
            if let WallpaperSource::Video { path }
            | WallpaperSource::Image { path }
            | WallpaperSource::Gif { path }
            | WallpaperSource::CustomShader { path } = &item.source
            {
                let already_queued = self.pending_thumbs.iter().any(|(k, _, _)| k == &key);
                if !already_queued {
                    self.pending_thumbs
                        .push_back((key, path.clone(), item.kind()));
                }
            }
        }
    }

    fn drain_thumb_tasks(&mut self) -> Vec<Task<Message>> {
        let mut tasks = Vec::new();
        while self.loading_thumbs < MAX_CONCURRENT_THUMBS {
            let Some((key, path, kind)) = self.pending_thumbs.pop_front() else {
                break;
            };
            self.loading_thumbs += 1;
            tasks.push(Task::perform(
                async move {
                    let handle = load_or_generate_thumbnail(path, kind).await;
                    (key, handle)
                },
                |(key, handle)| Message::ThumbLoaded { key, handle },
            ));
        }
        tasks
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                Task::none()
            }
            Message::Refresh => {
                self.bridge_status = check_gnome_bridge_status();
                self.rebuild_library_items();
                let mut tasks = vec![
                    Task::perform(fetch_status(), Message::StatusLoaded),
                    Task::perform(fetch_config(), Message::ConfigLoaded),
                ];
                tasks.extend(self.drain_thumb_tasks());
                Task::batch(tasks)
            }
            Message::ThumbLoaded { key, handle } => {
                self.loading_thumbs = self.loading_thumbs.saturating_sub(1);
                if let Some(h) = handle {
                    self.media_thumbs.insert(key, h);
                }
                Task::batch(self.drain_thumb_tasks())
            }
            Message::SyncGnomeBridge => {
                let res = install_gnome_bridge_extension();
                Task::done(Message::GnomeBridgeResult(res))
            }
            Message::GnomeBridgeResult(res) => {
                self.bridge_status = check_gnome_bridge_status();
                self.toast = Some(match res {
                    Ok(msg) => msg,
                    Err(err) => err,
                });
                Task::none()
            }
            Message::SyncGnomeBackdropNow => {
                let active = self.active_source().clone();
                self.last_synced_gnome_wp = Some(active.clone());
                Task::perform(
                    sync_gnome_wallpaper(active),
                    Message::SystemWallpaperSynced,
                )
            }
            Message::StatusLoaded(res) => {
                let mut sync_task = Task::none();
                if let Ok(ref st) = res {
                    if self.toast.as_deref() == Some("Starting engine") {
                        self.toast = None;
                    }
                    // Automatically sync GNOME's Overview/LockScreen backdrop once for the active wallpaper
                    if self.config.sync_system_wallpaper
                        && self.last_synced_gnome_wp.as_ref() != Some(&st.active_wallpaper)
                    {
                        self.last_synced_gnome_wp = Some(st.active_wallpaper.clone());
                        sync_task = Task::perform(
                            sync_gnome_wallpaper(st.active_wallpaper.clone()),
                            Message::SystemWallpaperSynced,
                        );
                    }
                }
                self.status = res.ok();
                sync_task
            }
            Message::ConfigLoaded(Ok(cfg)) => {
                self.config = cfg;
                self.rebuild_library_items();
                Task::batch(self.drain_thumb_tasks())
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
                self.apply_wallpaper(WallpaperSource::BuiltinShader { shader })
            }
            Message::AddShaderToPlaylist(shader) => Task::perform(
                send_req(IpcRequest::PlaylistAdd {
                    source: WallpaperSource::BuiltinShader { shader },
                }),
                Message::ActionResult,
            ),
            Message::ApplySource(source) => self.apply_wallpaper(source),
            Message::AddSourceToPlaylist(source) => Task::perform(
                send_req(IpcRequest::PlaylistAdd { source }),
                Message::ActionResult,
            ),
            Message::RemoveFromLibrary(source) => {
                self.config.library.retain(|item| item != &source);
                self.rebuild_library_items();
                self.save_and_sync_config("Removed from collection")
            }
            Message::ImportFiles => Task::perform(pick_wallpaper_files(), Message::FilesImported),
            Message::FilesImported(paths) => {
                if paths.is_empty() {
                    return Task::none();
                }
                let mut added = 0usize;
                for path in paths {
                    if let Ok(source) = WallpaperSource::from_path(&path)
                        && !self.config.library.contains(&source)
                    {
                        self.config.library.insert(0, source);
                        added += 1;
                    }
                }
                self.rebuild_library_items();
                let mut tasks = self.drain_thumb_tasks();
                if added > 0 {
                    let msg = format!("Imported {added} wallpaper{}", if added == 1 { "" } else { "s" });
                    tasks.push(self.save_and_sync_config(&msg));
                } else {
                    self.toast = Some("Selected file(s) already in your collection".to_string());
                }
                Task::batch(tasks)
            }
            Message::ImportFolder => Task::perform(pick_library_folder(), Message::FolderImported),
            Message::FolderImported(Some(dir)) => {
                let discovered = scan_folder_once(&dir);
                let mut added = 0usize;
                for source in discovered {
                    if !self.config.library.contains(&source) {
                        self.config.library.push(source);
                        added += 1;
                    }
                }
                self.rebuild_library_items();
                let mut tasks = self.drain_thumb_tasks();
                let msg = format!(
                    "Imported {added} item{} from {}",
                    if added == 1 { "" } else { "s" },
                    dir.file_name().and_then(|n| n.to_str()).unwrap_or("folder")
                );
                tasks.push(self.save_and_sync_config(&msg));
                Task::batch(tasks)
            }
            Message::FolderImported(None) => Task::none(),
            Message::BrowseCustomShader => {
                Task::perform(pick_wallpaper_files(), Message::CustomShaderPicked)
            }
            Message::CustomShaderPicked(paths) => {
                let Some(path) = paths.into_iter().next() else {
                    return Task::none();
                };
                match WallpaperSource::from_path(&path) {
                    Ok(source) if source.kind() == WallpaperKind::CustomShader => {
                        if !self.config.library.contains(&source) {
                            self.config.library.insert(0, source.clone());
                            let _ = self.config.save_default();
                            self.rebuild_library_items();
                        }
                        self.apply_wallpaper(source)
                    }
                    Ok(_) => {
                        self.toast = Some("Select a .wgsl or .glsl shader file".to_string());
                        Task::none()
                    }
                    Err(err) => {
                        self.toast = Some(err.to_string());
                        Task::none()
                    }
                }
            }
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
                    Ok(()) => self.toast = Some("Starting engine".to_string()),
                    Err(err) => self.toast = Some(err),
                }
                Task::perform(
                    async {
                        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                        fetch_status().await
                    },
                    Message::StatusLoaded,
                )
            }
            Message::StopDaemon => {
                self.status = None;
                self.last_synced_gnome_wp = None;
                Task::batch([
                    Task::perform(
                        async {
                            let res = send_req(IpcRequest::Shutdown).await;
                            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                            // Safety net in case a stale/duplicate lumerustd process is still alive
                            let _ = std::process::Command::new("pkill")
                                .args(["-x", "lumerustd"])
                                .status();
                            res.or_else(|_| Ok("Engine stopped".to_string()))
                        },
                        Message::ActionResult,
                    ),
                    Task::perform(restore_gnome_wallpaper(), Message::SystemWallpaperSynced),
                ])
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
            Message::ToggleSyncSystemWallpaper(v) => {
                self.config.sync_system_wallpaper = v;
                let mut tasks = vec![self.push_config()];
                if v {
                    let current = self.active_source().clone();
                    self.last_synced_gnome_wp = Some(current.clone());
                    tasks.push(Task::perform(
                        sync_gnome_wallpaper(current),
                        Message::SystemWallpaperSynced,
                    ));
                } else {
                    self.last_synced_gnome_wp = None;
                    tasks.push(Task::perform(
                        restore_gnome_wallpaper(),
                        Message::SystemWallpaperSynced,
                    ));
                }
                Task::batch(tasks)
            }
            Message::SystemWallpaperSynced(res) => {
                match res {
                    Ok(msg) => {
                        if self.active_tab == NavTab::Settings {
                            self.toast = Some(msg);
                        }
                    }
                    Err(err) => self.toast = Some(err),
                }
                Task::none()
            }
            Message::DismissToast => {
                self.toast = None;
                Task::none()
            }
            Message::CheckUpdates => {
                self.update_state = UpdateState::Checking;
                Task::perform(check_for_updates(), Message::UpdateChecked)
            }
            Message::UpdateChecked(res) => {
                match res {
                    Ok(UpdateCheckResult::UpToDate { latest }) => {
                        self.update_state = UpdateState::UpToDate { latest };
                    }
                    Ok(UpdateCheckResult::Available(info)) => {
                        self.update_state = UpdateState::Available(info);
                    }
                    Err(err) => {
                        if matches!(self.update_state, UpdateState::Checking) {
                            self.update_state = UpdateState::Error(err);
                        }
                    }
                }
                Task::none()
            }
            Message::StartUpdate => {
                if let UpdateState::Available(info) = self.update_state.clone() {
                    self.update_state = UpdateState::Installing(info.clone());
                    Task::perform(
                        download_and_install_update(info),
                        Message::UpdateInstalled,
                    )
                } else {
                    Task::none()
                }
            }
            Message::UpdateInstalled(res) => {
                match res {
                    Ok(msg) => {
                        self.update_state = UpdateState::Installed(msg.clone());
                        self.toast = Some(msg);
                    }
                    Err(err) => {
                        self.update_state = UpdateState::Error(err.clone());
                        self.toast = Some(err);
                    }
                }
                Task::none()
            }
            Message::OpenReleaseUrl(url) => {
                open_url_in_browser(&url);
                Task::none()
            }
            Message::RestartAfterUpdate => Task::perform(
                async {
                    let _ = IpcClient::default().send(&IpcRequest::Shutdown).await;
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                    relaunch_application();
                },
                |_| Message::DismissToast,
            ),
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

    fn active_source(&self) -> &WallpaperSource {
        self.status
            .as_ref()
            .map(|s| &s.active_wallpaper)
            .unwrap_or(&self.config.default_wallpaper)
    }

    fn apply_wallpaper(&mut self, source: WallpaperSource) -> Task<Message> {
        let monitor = self.target_monitor.clone();
        if let Some(ref mon) = monitor {
            self.config.monitors.insert(mon.clone(), source.clone());
        } else {
            self.config.default_wallpaper = source.clone();
        }
        let _ = self.config.save_default();

        let mut tasks = Vec::new();
        if self.status.is_some() {
            tasks.push(Task::perform(
                send_req(IpcRequest::SetWallpaper {
                    source: source.clone(),
                    monitor,
                }),
                Message::ActionResult,
            ));
        } else {
            match spawn_daemon_process() {
                Ok(()) => self.toast = Some("Starting engine".to_string()),
                Err(err) => self.toast = Some(err),
            }
            tasks.push(Task::perform(
                async {
                    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                    fetch_status().await
                },
                Message::StatusLoaded,
            ));
        }

        if self.config.sync_system_wallpaper {
            self.last_synced_gnome_wp = Some(source.clone());
            tasks.push(Task::perform(
                sync_gnome_wallpaper(source),
                Message::SystemWallpaperSynced,
            ));
        }
        Task::batch(tasks)
    }

    fn save_and_sync_config(&mut self, toast_msg: &str) -> Task<Message> {
        let _ = self.config.save_default();
        self.toast = Some(toast_msg.to_string());
        if self.status.is_some() {
            let cfg = self.config.clone();
            Task::perform(
                async move {
                    let _ = send_req(IpcRequest::UpdateConfig { config: cfg }).await;
                },
                |_| Message::Refresh,
            )
        } else {
            Task::none()
        }
    }

    fn push_config(&self) -> Task<Message> {
        let _ = self.config.save_default();
        let cfg = self.config.clone();
        Task::perform(
            send_req(IpcRequest::UpdateConfig { config: cfg }),
            Message::ActionResult,
        )
    }

    fn preview_for_source(&self, source: &WallpaperSource) -> Option<img_widget::Handle> {
        match source {
            WallpaperSource::BuiltinShader { shader } => self.shader_thumbs.get(shader).cloned(),
            WallpaperSource::CustomShader { .. } => Some(self.custom_shader_thumb.clone()),
            _ => self.media_thumbs.get(&source_cache_key(source)).cloned(),
        }
    }

    fn active_pause_rules_count(&self) -> usize {
        let sp = &self.config.smart_pause;
        [
            sp.pause_on_fullscreen,
            sp.pause_on_maximized,
            sp.pause_on_screen_lock,
            sp.pause_on_battery,
            sp.pause_on_power_saver,
        ]
        .into_iter()
        .filter(|&b| b)
        .count()
    }

    fn view(&self) -> Element<'_, Message> {
        row![self.view_sidebar(), self.view_main()]
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let brand = row![
            text("LumeRust").size(18).color(theme::TEXT_PRIMARY),
            Space::with_width(Length::Fill),
            container(
                text(format!("v{CURRENT_VERSION}"))
                    .size(10)
                    .color(theme::TEXT_SECONDARY)
            )
            .padding([3, 7])
            .style(theme::badge_style),
        ]
        .align_y(Alignment::Center);

        let nav_workspace = column![
            text("Workspace").size(11).color(theme::TEXT_MUTED),
            Space::with_height(4),
            self.nav_btn("Overview", NavTab::Overview, None),
            self.nav_btn(
                "Wallpapers",
                NavTab::Wallpapers,
                Some(self.library_items.len()),
            ),
            self.nav_btn("Shaders", NavTab::Shaders, Some(builtin_shaders().len())),
            self.nav_btn(
                "Playlist",
                NavTab::Playlist,
                Some(self.config.playlist.items.len()),
            ),
        ]
        .spacing(4);

        let nav_system = column![
            text("System").size(11).color(theme::TEXT_MUTED),
            Space::with_height(4),
            self.nav_btn("Settings", NavTab::Settings, None),
        ]
        .spacing(4);

        let engine_card = if let Some(ref st) = self.status {
            let state_line = if st.paused {
                format!("Paused · {}", st.pause_reason.as_deref().unwrap_or("manual"))
            } else {
                format!("Live · {} fps", st.fps_cap)
            };

            container(
                column![
                    row![
                        text("●").size(8).color(theme::STATUS_LIVE),
                        text(state_line).size(12).color(theme::TEXT_PRIMARY),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    text(&st.backend).size(11).color(theme::TEXT_MUTED),
                    Space::with_height(4),
                    row![
                        button(
                            text(if st.paused { "Resume" } else { "Pause" })
                                .size(12)
                                .width(Length::Fill)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .width(Length::FillPortion(2))
                        .padding([7, 8])
                        .style(theme::secondary_button)
                        .on_press(Message::TogglePause),
                        button(
                            text("Stop")
                                .size(12)
                                .width(Length::Fill)
                                .align_x(iced::alignment::Horizontal::Center)
                        )
                        .width(Length::FillPortion(1))
                        .padding([7, 6])
                        .style(theme::ghost_button)
                        .on_press(Message::StopDaemon),
                    ]
                    .spacing(6),
                ]
                .spacing(6),
            )
            .padding(12)
            .width(Length::Fill)
            .style(theme::card_style)
        } else {
            container(
                column![
                    row![
                        text("○").size(8).color(theme::STATUS_OFF),
                        text("Engine offline").size(12).color(theme::TEXT_SECONDARY),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    text("Start daemon to render")
                        .size(11)
                        .color(theme::TEXT_MUTED),
                    Space::with_height(4),
                    button(
                        text("Start engine")
                            .size(12)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center)
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(theme::primary_button)
                    .on_press(Message::StartDaemon),
                ]
                .spacing(6),
            )
            .padding(12)
            .width(Length::Fill)
            .style(theme::card_style)
        };

        container(
            column![
                brand,
                Space::with_height(20),
                nav_workspace,
                Space::with_height(18),
                nav_system,
                Space::with_height(Length::Fill),
                engine_card,
            ]
            .height(Length::Fill),
        )
        .width(212)
        .height(Length::Fill)
        .padding(14)
        .style(theme::sidebar_style)
        .into()
    }

    fn nav_btn(
        &self,
        label: &'static str,
        tab: NavTab,
        count: Option<usize>,
    ) -> Element<'_, Message> {
        let active = self.active_tab == tab;
        let mut r = row![text(label).size(13)].align_y(Alignment::Center);
        if let Some(c) = count {
            r = r
                .push(Space::with_width(Length::Fill))
                .push(text(c.to_string()).size(11).color(theme::TEXT_MUTED));
        }
        button(r)
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::nav_button(active))
            .on_press(Message::SelectTab(tab))
            .into()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let mut body = column![].spacing(16);

        if matches!(
            self.bridge_status,
            GnomeBridgeStatus::Missing | GnomeBridgeStatus::NeedsReloginOrEnable
        ) {
            let msg = match self.bridge_status {
                GnomeBridgeStatus::Missing => {
                    "GNOME Bridge extension not installed — wallpaper runs in a window until installed"
                }
                _ => {
                    "GNOME Bridge synced — log out and back in once to activate background pinning"
                }
            };
            body = body.push(
                container(
                    row![
                        text(msg).size(12).color(theme::TEXT_SECONDARY),
                        Space::with_width(Length::Fill),
                        button(text("Sync extension").size(12))
                            .padding([6, 12])
                            .style(theme::secondary_button)
                            .on_press(Message::SyncGnomeBridge),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .padding([10, 14])
                .width(Length::Fill)
                .style(theme::notice_style),
            );
        }

        match &self.update_state {
            UpdateState::Available(info) => {
                let size_str = info
                    .asset
                    .as_ref()
                    .map(|a| {
                        format!(
                            " · {} ({})",
                            info.install_kind.label(),
                            format_mb(a.size_bytes)
                        )
                    })
                    .unwrap_or_default();
                let mut action_row = row![
                    text(format!("LumeRust v{} available{size_str}", info.version))
                        .size(12)
                        .color(theme::TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    button(text("Release notes").size(12))
                        .padding([6, 10])
                        .style(theme::ghost_button)
                        .on_press(Message::OpenReleaseUrl(info.html_url.clone())),
                ]
                .spacing(8)
                .align_y(Alignment::Center);

                if info.asset.is_some() {
                    action_row = action_row.push(
                        button(text("Update now").size(12))
                            .padding([6, 14])
                            .style(theme::primary_button)
                            .on_press(Message::StartUpdate),
                    );
                }

                body = body.push(
                    container(action_row)
                        .padding([10, 14])
                        .width(Length::Fill)
                        .style(theme::notice_style),
                );
            }
            UpdateState::Installing(info) => {
                body = body.push(
                    container(
                        text(format!(
                            "Downloading & verifying LumeRust v{} ({})...",
                            info.version,
                            info.install_kind.label()
                        ))
                        .size(12)
                        .color(theme::TEXT_SECONDARY),
                    )
                    .padding([10, 14])
                    .width(Length::Fill)
                    .style(theme::notice_style),
                );
            }
            UpdateState::Installed(msg) => {
                body = body.push(
                    container(
                        row![
                            text(msg).size(12).color(theme::TEXT_PRIMARY),
                            Space::with_width(Length::Fill),
                            button(text("Restart LumeRust").size(12))
                                .padding([6, 14])
                                .style(theme::primary_button)
                                .on_press(Message::RestartAfterUpdate),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 14])
                    .width(Length::Fill)
                    .style(theme::notice_style),
                );
            }
            _ => {}
        }

        if let Some(ref msg) = self.toast {
            body = body.push(
                container(
                    row![
                        text(msg).size(12).color(theme::TEXT_SECONDARY),
                        Space::with_width(Length::Fill),
                        button(text("×").size(13))
                            .padding([2, 8])
                            .style(theme::ghost_button)
                            .on_press(Message::DismissToast),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .width(Length::Fill)
                .style(theme::badge_style),
            );
        }

        let content: Element<'_, Message> = match self.active_tab {
            NavTab::Overview => self.view_overview(),
            NavTab::Wallpapers => self.view_wallpapers(),
            NavTab::Shaders => self.view_shaders(),
            NavTab::Playlist => self.view_playlist(),
            NavTab::Settings => self.view_settings(),
        };

        body = body.push(content);

        container(
            scrollable(body.padding(Padding::from([20, 24])))
                .style(theme::mono_scrollable)
                .height(Length::Fill)
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_overview(&self) -> Element<'_, Message> {
        let header = row![
            column![
                text("Overview").size(22).color(theme::TEXT_PRIMARY),
                text("Wallpaper engine dashboard & collection")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            button(text("Refresh").size(12))
                .padding([8, 12])
                .style(theme::ghost_button)
                .on_press(Message::Refresh),
            button(text("+ Import").size(12))
                .padding([8, 16])
                .style(theme::primary_button)
                .on_press(Message::ImportFiles),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        // 4-Column Admin KPI Bento Row (100% real telemetry)
        let ram_val = match self.status.as_ref() {
            Some(s) if s.memory_mb > 0.1 => format!("{:.1} MB", s.memory_mb),
            Some(_) => "Active".to_string(),
            None => "Offline".to_string(),
        };
        let ram_sub = if self.status.is_some() {
            "lumerustd RSS"
        } else {
            "Daemon stopped"
        };

        let fps_val = format!("{} fps", self.config.performance.fps_cap);
        let fps_sub = format!(
            "{} · {}",
            self.config.performance.scale_mode.label(),
            if self.config.performance.hardware_decode {
                "VA-API"
            } else {
                "Software"
            }
        );

        let col_val = format!("{}", self.library_items.len());
        let col_sub = format!("{} in playlist", self.config.playlist.items.len());

        let mon_count = self.status.as_ref().map(|s| s.monitors.len()).unwrap_or(1);
        let mon_val = format!(
            "{mon_count} display{}",
            if mon_count == 1 { "" } else { "s" }
        );
        let mon_sub = match self.status.as_ref() {
            Some(s) if s.paused => format!("Paused · {}", s.pause_reason.as_deref().unwrap_or("manual")),
            Some(_) => "Rendering live".to_string(),
            None => "Standby".to_string(),
        };

        let kpi_row = row![
            kpi_card("Engine memory", ram_val, ram_sub.to_string()),
            kpi_card("Frame rate", fps_val, fps_sub),
            kpi_card("Collection", col_val, col_sub),
            kpi_card("Displays", mon_val, mon_sub),
        ]
        .spacing(12);

        // Asymmetric Middle Bento: Active Stage (left) + Breakdown & Health (right)
        let middle_bento = row![
            container(self.view_active_stage_bento()).width(Length::FillPortion(5)),
            container(self.view_health_bento()).width(Length::FillPortion(3)),
        ]
        .spacing(12);

        // Bottom: User's Imported Wallpapers Grid (empty by default until user imports!)
        let collection_header = row![
            column![
                text("My wallpapers").size(15).color(theme::TEXT_PRIMARY),
                text(if self.library_items.is_empty() {
                    "Import videos, GIFs, images, or shaders to start your collection".to_string()
                } else {
                    format!("{} imported item(s)", self.library_items.len())
                })
                .size(11)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            if !self.library_items.is_empty() {
                Element::from(
                    button(text("Manage all →").size(12))
                        .padding([6, 12])
                        .style(theme::ghost_button)
                        .on_press(Message::SelectTab(NavTab::Wallpapers)),
                )
            } else {
                Element::from(
                    button(text("Browse shaders →").size(12))
                        .padding([6, 12])
                        .style(theme::ghost_button)
                        .on_press(Message::SelectTab(NavTab::Shaders)),
                )
            },
        ]
        .align_y(Alignment::Center);

        let collection_view = if self.library_items.is_empty() {
            self.view_empty_upload_card()
        } else {
            let preview_slice: Vec<&LibraryItem> = self.library_items.iter().take(6).collect();
            self.view_wallpaper_grid(&preview_slice)
        };

        column![header, kpi_row, middle_bento, collection_header, collection_view]
            .spacing(16)
            .into()
    }

    fn view_active_stage_bento(&self) -> Element<'_, Message> {
        let active_source = self.active_source();
        let preview: Element<'_, Message> = if let Some(handle) = self.preview_for_source(active_source)
        {
            container(
                img_widget(handle)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover),
            )
            .width(224)
            .height(126)
            .style(theme::thumb_frame_style)
            .clip(true)
            .into()
        } else {
            container(text("No preview").size(11).color(theme::TEXT_MUTED))
                .width(224)
                .height(126)
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Center)
                .style(theme::thumb_frame_style)
                .into()
        };

        let title = truncate_label(&clean_source_title(active_source), 22);
        let kind_label = source_kind_label(active_source);

        let mut fps_seg = row![].spacing(2);
        for fps in [24u32, 30, 60] {
            fps_seg = fps_seg.push(
                button(text(format!("{fps}")).size(11))
                    .padding([4, 8])
                    .style(theme::segment_button(self.config.performance.fps_cap == fps))
                    .on_press(Message::SetFps(fps)),
            );
        }
        let fps_control = container(fps_seg)
            .padding(2)
            .style(theme::segment_shell_style);

        let controls = row![
            button(
                text(if self.status.as_ref().is_some_and(|s| s.paused) {
                    "Resume"
                } else {
                    "Pause"
                })
                .size(11)
            )
            .padding([6, 10])
            .style(theme::secondary_button)
            .on_press(Message::TogglePause),
            button(
                text(if self.config.audio.muted {
                    "Muted"
                } else {
                    "Sound"
                })
                .size(11)
            )
            .padding([6, 10])
            .style(theme::secondary_button)
            .on_press(Message::ToggleMute(!self.config.audio.muted)),
            fps_control,
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let right_meta = column![
            text("Active stage").size(11).color(theme::TEXT_MUTED),
            text(title).size(18).color(theme::TEXT_PRIMARY),
            text(format!("{kind_label} · {}", self.config.performance.scale_mode.label()))
                .size(12)
                .color(theme::TEXT_SECONDARY),
            Space::with_height(Length::Fill),
            controls,
        ]
        .spacing(4)
        .height(126)
        .width(Length::Fill);

        container(
            row![preview, right_meta]
                .spacing(16)
                .align_y(Alignment::Center),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
    }

    fn view_health_bento(&self) -> Element<'_, Message> {
        let mut videos = 0u32;
        let mut gifs = 0u32;
        let mut images = 0u32;
        let mut shaders = 0u32;
        for item in &self.library_items {
            match item.kind() {
                WallpaperKind::Video => videos += 1,
                WallpaperKind::Gif => gifs += 1,
                WallpaperKind::Image => images += 1,
                WallpaperKind::CustomShader | WallpaperKind::BuiltinShader => shaders += 1,
            }
        }
        let total = (videos + gifs + images + shaders).max(1);

        let bars = column![
            metric_bar_row("Videos", videos, total, 0.90),
            metric_bar_row("Images & GIFs", images + gifs, total, 0.62),
            metric_bar_row("Custom shaders", shaders, total, 0.42),
        ]
        .spacing(8);

        let rules_active = self.active_pause_rules_count();

        container(
            column![
                row![
                    text("System status").size(13).color(theme::TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    text(format!("{rules_active}/5 rules"))
                        .size(11)
                        .color(theme::TEXT_MUTED),
                ]
                .align_y(Alignment::Center),
                bars,
                horizontal_rule(1),
                row![
                    text(if self.config.sync_system_wallpaper {
                        "GNOME backdrop sync: On"
                    } else {
                        "GNOME backdrop sync: Off"
                    })
                    .size(11)
                    .color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    button(text("Sync now").size(11))
                        .padding([4, 9])
                        .style(theme::secondary_button)
                        .on_press(Message::SyncGnomeBackdropNow),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(10),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
    }

    fn view_empty_upload_card(&self) -> Element<'_, Message> {
        container(
            column![
                text("No wallpapers imported yet")
                    .size(16)
                    .color(theme::TEXT_PRIMARY),
                text("Upload MP4, WebM, MKV, GIF, PNG, JPG, or WGSL files to build your personal grid.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
                Space::with_height(8),
                row![
                    button(text("+ Import files").size(12))
                        .padding([9, 18])
                        .style(theme::primary_button)
                        .on_press(Message::ImportFiles),
                    button(text("Import folder").size(12))
                        .padding([9, 16])
                        .style(theme::secondary_button)
                        .on_press(Message::ImportFolder),
                ]
                .spacing(10),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .padding(Padding::from([34, 24]))
        .width(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .style(theme::dropzone_style)
        .into()
    }

    fn view_wallpapers(&self) -> Element<'_, Message> {
        let header = row![
            column![
                text("Wallpapers").size(22).color(theme::TEXT_PRIMARY),
                text(format!("{} item(s) in your collection", self.library_items.len()))
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            button(text("Import folder").size(12))
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::ImportFolder),
            button(text("+ Import files").size(12))
                .padding([8, 16])
                .style(theme::primary_button)
                .on_press(Message::ImportFiles),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if self.library_items.is_empty() {
            return column![header, self.view_empty_upload_card()]
                .spacing(16)
                .into();
        }

        let mut filter_seg = row![].spacing(2);
        for f in MediaFilter::ALL {
            filter_seg = filter_seg.push(
                button(text(f.label()).size(12))
                    .padding([6, 11])
                    .style(theme::segment_button(self.media_filter == *f))
                    .on_press(Message::FilterChanged(*f)),
            );
        }
        let filter_bar = container(filter_seg)
            .padding(3)
            .style(theme::segment_shell_style);

        let toolbar = row![
            text_input("Search collection", &self.search_query)
                .on_input(Message::SearchChanged)
                .padding([8, 14])
                .style(theme::mono_input)
                .width(Length::Fill),
            filter_bar,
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

        let grid = if filtered.is_empty() {
            container(
                text("No imported wallpapers match your search")
                    .size(13)
                    .color(theme::TEXT_MUTED),
            )
            .padding(28)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .style(theme::card_style)
            .into()
        } else {
            self.view_wallpaper_grid(&filtered)
        };

        column![header, toolbar, grid].spacing(16).into()
    }

    fn view_wallpaper_grid(&self, items: &[&LibraryItem]) -> Element<'_, Message> {
        let active_wp = self.active_source();
        let mut rows_col = column![].spacing(12);

        for chunk in items.chunks(3) {
            let mut r = row![].spacing(12);
            for item in chunk {
                let is_active = *active_wp == item.source;
                let spec = if is_active {
                    format!("Active · {}", item.ext)
                } else {
                    format!("{} · {}", item.ext, item.size_label)
                };
                let title = truncate_label(&strip_extension(&item.name), 20);
                let thumb = self.preview_for_source(&item.source);

                let thumb_view: Element<'_, Message> = if let Some(handle) = thumb {
                    container(
                        img_widget(handle)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .content_fit(ContentFit::Cover),
                    )
                    .width(Length::Fill)
                    .height(126)
                    .style(theme::thumb_frame_style)
                    .clip(true)
                    .into()
                } else {
                    container(text(item.ext.clone()).size(11).color(theme::TEXT_MUTED))
                        .width(Length::Fill)
                        .height(126)
                        .align_x(iced::alignment::Horizontal::Center)
                        .align_y(iced::alignment::Vertical::Center)
                        .style(theme::thumb_frame_style)
                        .into()
                };

                let footer = row![
                    column![
                        text(title).size(13).color(theme::TEXT_PRIMARY),
                        text(spec).size(11).color(if is_active {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_MUTED
                        }),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(
                        text("+")
                            .size(13)
                            .align_x(iced::alignment::Horizontal::Center)
                            .align_y(iced::alignment::Vertical::Center)
                    )
                    .width(26)
                    .height(26)
                    .padding(0)
                    .style(theme::icon_button)
                    .on_press(Message::AddSourceToPlaylist(item.source.clone())),
                    button(
                        text("×")
                            .size(13)
                            .align_x(iced::alignment::Horizontal::Center)
                            .align_y(iced::alignment::Vertical::Center)
                    )
                    .width(26)
                    .height(26)
                    .padding(0)
                    .style(theme::icon_button)
                    .on_press(Message::RemoveFromLibrary(item.source.clone())),
                ]
                .spacing(6)
                .padding(Padding {
                    top: 8.0,
                    right: 4.0,
                    bottom: 2.0,
                    left: 4.0,
                })
                .align_y(Alignment::Center);

                let tile = button(column![thumb_view, footer])
                    .width(Length::FillPortion(1))
                    .padding(8)
                    .style(theme::tile_button(is_active))
                    .on_press(Message::ApplySource(item.source.clone()));

                r = r.push(tile);
            }
            for _ in chunk.len()..3 {
                r = r.push(Space::with_width(Length::FillPortion(1)));
            }
            rows_col = rows_col.push(r);
        }

        rows_col.into()
    }

    fn view_shaders(&self) -> Element<'_, Message> {
        let header = row![
            column![
                text("Shaders").size(22).color(theme::TEXT_PRIMARY),
                text("Built-in real-time WGSL shaders running natively on wgpu")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            button(text("Load custom .wgsl").size(12))
                .padding([8, 16])
                .style(theme::primary_button)
                .on_press(Message::BrowseCustomShader),
        ]
        .align_y(Alignment::Center);

        let active_wp = self.active_source();

        let mut list = column![].spacing(12);
        for info in builtin_shaders() {
            let is_active = matches!(
                active_wp,
                WallpaperSource::BuiltinShader { shader } if *shader == info.shader
            );

            let preview: Element<'_, Message> =
                if let Some(handle) = self.shader_thumbs.get(&info.shader) {
                    container(
                        img_widget(handle.clone())
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .content_fit(ContentFit::Cover),
                    )
                    .width(240)
                    .height(135)
                    .style(theme::thumb_frame_style)
                    .clip(true)
                    .into()
                } else {
                    Space::with_width(240).into()
                };

            let card_body = row![
                preview,
                column![
                    row![
                        text(info.name).size(16).color(theme::TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        text(if is_active { "Active" } else { "WGSL" })
                            .size(11)
                            .color(if is_active {
                                theme::TEXT_PRIMARY
                            } else {
                                theme::TEXT_MUTED
                            }),
                    ]
                    .align_y(Alignment::Center),
                    text(info.description)
                        .size(12)
                        .color(theme::TEXT_SECONDARY),
                    Space::with_height(Length::Fill),
                    row![
                        text("Click card to apply")
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        Space::with_width(Length::Fill),
                        button(text("+ Queue").size(12))
                            .padding([6, 12])
                            .style(theme::secondary_button)
                            .on_press(Message::AddShaderToPlaylist(info.shader)),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(6)
                .height(135)
                .width(Length::Fill),
            ]
            .spacing(16)
            .align_y(Alignment::Center);

            list = list.push(
                button(card_body)
                    .width(Length::Fill)
                    .padding(12)
                    .style(theme::tile_button(is_active))
                    .on_press(Message::ApplyShader(info.shader)),
            );
        }

        column![header, list].spacing(16).into()
    }

    fn view_playlist(&self) -> Element<'_, Message> {
        let header = row![
            column![
                text("Playlist").size(22).color(theme::TEXT_PRIMARY),
                text(format!("{} queued item(s)", self.config.playlist.items.len()))
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            button(text("Clear").size(12))
                .padding([8, 12])
                .style(theme::ghost_button)
                .on_press(Message::PlaylistClear),
            button(text("Previous").size(12))
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::PlaylistPrev),
            button(text("Next").size(12))
                .padding([8, 16])
                .style(theme::primary_button)
                .on_press(Message::PlaylistNext),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let intervals = [5u64, 15, 30, 60];
        let mut interval_seg = row![].spacing(2);
        for mins in intervals {
            interval_seg = interval_seg.push(
                button(text(format!("{mins}m")).size(12))
                    .padding([5, 11])
                    .style(theme::segment_button(
                        self.config.playlist.interval_minutes == mins,
                    ))
                    .on_press(Message::SetPlaylistInterval(mins)),
            );
        }
        let interval_bar = container(interval_seg)
            .padding(3)
            .style(theme::segment_shell_style);

        let controls = container(
            row![
                toggler(self.config.playlist.enabled)
                    .label("Auto-rotate")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::TogglePlaylist),
                Space::with_width(24),
                toggler(self.config.playlist.shuffle)
                    .label("Shuffle")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::ToggleShuffle),
                Space::with_width(Length::Fill),
                text("Interval").size(12).color(theme::TEXT_SECONDARY),
                interval_bar,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card_style);

        let mut list = column![].spacing(8);
        if self.config.playlist.items.is_empty() {
            list = list.push(
                container(
                    text("Queue is empty — click '+' on any wallpaper or shader")
                        .size(13)
                        .color(theme::TEXT_MUTED),
                )
                .padding(28)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center)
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
                            text(clean_source_title(item))
                                .size(13)
                                .color(theme::TEXT_PRIMARY),
                            text(source_kind_label(item))
                                .size(11)
                                .color(theme::TEXT_MUTED),
                            Space::with_width(Length::Fill),
                            button(text("Play").size(12))
                                .padding([5, 12])
                                .style(theme::secondary_button)
                                .on_press(Message::ApplySource(item.clone())),
                            button(text("Remove").size(12))
                                .padding([5, 10])
                                .style(theme::ghost_button)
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

        column![header, controls, list].spacing(16).into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let header = text("Settings").size(22).color(theme::TEXT_PRIMARY);

        let mut fps_seg = row![].spacing(2);
        for fps in [24u32, 30, 60] {
            fps_seg = fps_seg.push(
                button(text(format!("{fps}")).size(12))
                    .padding([5, 11])
                    .style(theme::segment_button(self.config.performance.fps_cap == fps))
                    .on_press(Message::SetFps(fps)),
            );
        }
        let fps_bar = container(fps_seg)
            .padding(3)
            .style(theme::segment_shell_style);

        let mut scale_seg = row![].spacing(2);
        for mode in ScaleMode::ALL {
            scale_seg = scale_seg.push(
                button(text(mode.label()).size(12))
                    .padding([5, 12])
                    .style(theme::segment_button(
                        self.config.performance.scale_mode == *mode,
                    ))
                    .on_press(Message::SetScale(*mode)),
            );
        }
        let scale_bar = container(scale_seg)
            .padding(3)
            .style(theme::segment_shell_style);

        let mut monitor_seg = row![
            button(text("All").size(12))
                .padding([5, 11])
                .style(theme::segment_button(self.target_monitor.is_none()))
                .on_press(Message::SelectMonitor(None))
        ]
        .spacing(2);
        if let Some(ref st) = self.status {
            for mon in &st.monitors {
                let selected = self.target_monitor.as_deref() == Some(mon.as_str());
                monitor_seg = monitor_seg.push(
                    button(text(mon).size(12))
                        .padding([5, 11])
                        .style(theme::segment_button(selected))
                        .on_press(Message::SelectMonitor(Some(mon.clone()))),
                );
            }
        }
        let monitor_bar = container(monitor_seg)
            .padding(3)
            .style(theme::segment_shell_style);

        let rendering_card = container(
            column![
                text("Rendering & display")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
                row![
                    text("Target monitor").size(13).color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    monitor_bar,
                ]
                .align_y(Alignment::Center),
                horizontal_rule(1),
                row![
                    text(format!("Frame rate cap · {} fps", self.config.performance.fps_cap))
                        .size(13)
                        .color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    fps_bar,
                ]
                .align_y(Alignment::Center),
                slider(15..=60, self.config.performance.fps_cap, Message::SetFps)
                    .style(theme::mono_slider)
                    .width(Length::Fill),
                horizontal_rule(1),
                row![
                    text("Scale mode").size(13).color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    scale_bar,
                ]
                .align_y(Alignment::Center),
                horizontal_rule(1),
                row![
                    text(format!(
                        "Fade transition · {} ms",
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
                horizontal_rule(1),
                setting_toggle_row(
                    "Hardware video decode",
                    "Prefer VA-API / NVDEC to keep laptop CPU usage low",
                    self.config.performance.hardware_decode,
                    Message::ToggleHwDecode,
                ),
            ]
            .spacing(14),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        let audio_card = container(
            column![
                text("Audio").size(15).color(theme::TEXT_PRIMARY),
                setting_toggle_row(
                    "Mute video audio",
                    "Keep wallpaper videos silent by default",
                    self.config.audio.muted,
                    Message::ToggleMute,
                ),
                setting_toggle_row(
                    "Auto-mute during other audio",
                    "Silence wallpaper whenever music, browser, or game audio plays",
                    self.config.audio.auto_mute_on_other_audio,
                    Message::ToggleAutoMuteOther,
                ),
                row![
                    text(format!(
                        "Volume · {}%",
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

        let pause_card = container(
            column![
                text("Smart auto-pause").size(15).color(theme::TEXT_PRIMARY),
                setting_toggle_row(
                    "Fullscreen app",
                    "Pause rendering while a game or video is fullscreen",
                    self.config.smart_pause.pause_on_fullscreen,
                    Message::ToggleSmartPauseFullscreen,
                ),
                setting_toggle_row(
                    "Maximized window",
                    "Pause when any desktop window covers the monitor",
                    self.config.smart_pause.pause_on_maximized,
                    Message::ToggleSmartPauseMaximized,
                ),
                setting_toggle_row(
                    "Screen lock",
                    "Stop frames immediately when the session locks",
                    self.config.smart_pause.pause_on_screen_lock,
                    Message::ToggleSmartPauseLock,
                ),
                setting_toggle_row(
                    "On battery",
                    "Conserve laptop power via UPower D-Bus",
                    self.config.smart_pause.pause_on_battery,
                    Message::ToggleSmartPauseBattery,
                ),
                setting_toggle_row(
                    "Power-saver profile",
                    "Pause automatically in GNOME power-saver mode",
                    self.config.smart_pause.pause_on_power_saver,
                    Message::ToggleSmartPausePowerSaver,
                ),
            ]
            .spacing(14),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        let desktop_card = container(
            column![
                text("Desktop integration").size(15).color(theme::TEXT_PRIMARY),
                setting_toggle_row(
                    "Match GNOME Overview & Lock Screen",
                    "Sync a still frame of your active wallpaper into GNOME settings (fixes Overview & Blur My Shell backdrop)",
                    self.config.sync_system_wallpaper,
                    Message::ToggleSyncSystemWallpaper,
                ),
                row![
                    text("Force refresh GNOME backdrop now")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    Space::with_width(Length::Fill),
                    button(text("Sync backdrop").size(12))
                        .padding([6, 12])
                        .style(theme::secondary_button)
                        .on_press(Message::SyncGnomeBackdropNow),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        let update_status_text = match &self.update_state {
            UpdateState::Idle => format!(
                "Current version v{CURRENT_VERSION} · {}",
                self.install_kind.label()
            ),
            UpdateState::Checking => "Checking GitHub Releases...".to_string(),
            UpdateState::UpToDate { latest } => {
                format!("Up to date (v{latest}) · {}", self.install_kind.label())
            }
            UpdateState::Available(info) => format!(
                "Update available: v{} · {}",
                info.version,
                info.install_kind.label()
            ),
            UpdateState::Installing(info) => {
                format!("Downloading & verifying v{}...", info.version)
            }
            UpdateState::Installed(msg) => msg.clone(),
            UpdateState::Error(err) => format!("Update check failed: {err}"),
        };

        let mut update_actions = row![
            column![
                text("Software update").size(13).color(theme::TEXT_PRIMARY),
                text(update_status_text).size(11).color(theme::TEXT_MUTED),
            ]
            .spacing(2)
            .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        match &self.update_state {
            UpdateState::Checking | UpdateState::Installing(_) => {}
            UpdateState::Available(info) => {
                update_actions = update_actions.push(
                    button(text("Release notes").size(12))
                        .padding([7, 12])
                        .style(theme::ghost_button)
                        .on_press(Message::OpenReleaseUrl(info.html_url.clone())),
                );
                if info.asset.is_some() {
                    update_actions = update_actions.push(
                        button(text(format!("Install v{}", info.version)).size(12))
                            .padding([7, 14])
                            .style(theme::primary_button)
                            .on_press(Message::StartUpdate),
                    );
                }
            }
            UpdateState::Installed(_) => {
                update_actions = update_actions.push(
                    button(text("Restart app").size(12))
                        .padding([7, 14])
                        .style(theme::primary_button)
                        .on_press(Message::RestartAfterUpdate),
                );
            }
            _ => {
                update_actions = update_actions.push(
                    button(text("Check for updates").size(12))
                        .padding([7, 12])
                        .style(theme::secondary_button)
                        .on_press(Message::CheckUpdates),
                );
            }
        }

        let updates_card = container(
            column![
                text("Updates").size(15).color(theme::TEXT_PRIMARY),
                update_actions,
            ]
            .spacing(14),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        column![
            header,
            rendering_card,
            audio_card,
            pause_card,
            desktop_card,
            updates_card
        ]
        .spacing(14)
        .into()
    }
}

fn kpi_card<'a>(label: &'a str, value: String, subtitle: String) -> Element<'a, Message> {
    container(
        column![
            text(label).size(11).color(theme::TEXT_MUTED),
            Space::with_height(4),
            text(value).size(20).color(theme::TEXT_PRIMARY),
            text(subtitle).size(11).color(theme::TEXT_SECONDARY),
        ]
        .spacing(2),
    )
    .padding(14)
    .width(Length::FillPortion(1))
    .style(theme::stat_card_style)
    .into()
}

fn metric_bar_row<'a>(
    label: &'a str,
    count: u32,
    total: u32,
    shade: f32,
) -> Element<'a, Message> {
    let pct = ((count as f32 / total.max(1) as f32) * 100.0).round() as u16;
    let filled = pct.clamp(if count > 0 { 6 } else { 0 }, 100);
    let empty = 100u16.saturating_sub(filled);

    let mut bar = row![].height(6).width(Length::Fill);
    if filled > 0 {
        bar = bar.push(
            container(Space::new(Length::Fill, Length::Fill))
                .width(Length::FillPortion(filled))
                .height(6)
                .style(theme::bar_fill_style(shade)),
        );
    }
    if empty > 0 {
        bar = bar.push(Space::with_width(Length::FillPortion(empty)));
    }

    column![
        row![
            text(label).size(11).color(theme::TEXT_SECONDARY),
            Space::with_width(Length::Fill),
            text(count.to_string()).size(11).color(theme::TEXT_PRIMARY),
        ]
        .align_y(Alignment::Center),
        container(bar)
            .width(Length::Fill)
            .height(6)
            .style(theme::bar_track_style),
    ]
    .spacing(4)
    .into()
}

fn build_library_items(sources: &[WallpaperSource]) -> Vec<LibraryItem> {
    sources.iter().filter_map(item_from_source).collect()
}

fn primary_screen_size() -> Option<(f32, f32)> {
    let out = std::process::Command::new("xrandr")
        .arg("--current")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text
        .lines()
        .find(|l| l.contains(" connected primary "))
        .or_else(|| text.lines().find(|l| l.contains(" connected ")))?;
    let geom = line
        .split_whitespace()
        .find(|tok| tok.contains('x') && tok.contains('+'))?;
    let (w, rest) = geom.split_once('x')?;
    let h = rest.split('+').next()?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn setting_toggle_row<'a>(
    title: &'a str,
    subtitle: &'a str,
    value: bool,
    on_toggle: fn(bool) -> Message,
) -> Element<'a, Message> {
    row![
        column![
            text(title).size(13).color(theme::TEXT_PRIMARY),
            text(subtitle).size(11).color(theme::TEXT_MUTED),
        ]
        .spacing(2)
        .width(Length::Fill),
        toggler(value).style(theme::mono_toggler).on_toggle(on_toggle),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn clean_source_title(source: &WallpaperSource) -> String {
    match source {
        WallpaperSource::BuiltinShader { shader } => shader.display_name().to_string(),
        _ => strip_extension(&source.label()),
    }
}

fn source_kind_label(source: &WallpaperSource) -> &'static str {
    match source.kind() {
        WallpaperKind::Video => "Video",
        WallpaperKind::Image => "Image",
        WallpaperKind::Gif => "GIF",
        WallpaperKind::BuiltinShader => "WGSL",
        WallpaperKind::CustomShader => "Shader",
    }
}

fn strip_extension(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => name.to_string(),
    }
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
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
