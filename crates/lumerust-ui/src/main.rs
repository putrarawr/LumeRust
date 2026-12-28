mod chart;
mod glass_shader;
mod icons;
mod library;
mod theme;
mod thumbs;
mod updater;

use chart::telemetry_chart;
use glass_shader::liquid_glass_backdrop;
use iced::widget::{
    Space, button, column, container, image as img_widget, row, scrollable, slider, stack, text,
    text_input, toggler,
};
use iced::{Alignment, ContentFit, Element, Event, Length, Padding, Subscription, Task, window};
use icons::{IconKind, brand_logo_mark, icon};
use library::{
    LibraryItem, item_from_source, pick_library_folder, pick_wallpaper_files, scan_folder_once,
    spawn_daemon_process,
};
use lumerust_core::shaders::builtin_shaders;
use lumerust_core::{
    BuiltinShader, Config, DaemonStatus, IpcClient, IpcRequest, IpcResponse, PowerPreset,
    ScaleMode, VisualGradingConfig, WallpaperKind, WallpaperSource,
};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Duration;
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
const HISTORY_LEN: usize = 12;

fn main() -> iced::Result {
    // Centered floating modal popup with comfortable top & bottom breathing room
    let (screen_w, screen_h) = primary_screen_size().unwrap_or((1366.0, 768.0));
    let win_w = (screen_w * 0.78).clamp(920.0, 1180.0);
    let win_h = (screen_h * 0.78).clamp(560.0, 740.0);

    let win_settings = window::Settings {
        size: iced::Size::new(win_w, win_h),
        position: window::Position::Centered,
        min_size: Some(iced::Size::new(860.0, 520.0)),
        transparent: true,
        icon: thumbs::app_window_icon(),
        platform_specific: window::settings::PlatformSpecific {
            application_id: "lumerust-ui".to_string(),
            ..Default::default()
        },
        ..Default::default()
    };

    iced::application("LumeRust", LumeUi::update, LumeUi::view)
        .subscription(LumeUi::subscription)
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

impl NavTab {
    fn breadcrumb(&self) -> &'static str {
        match self {
            Self::Overview => "Dashboard",
            Self::Wallpapers => "Wallpapers",
            Self::Shaders => "Shaders",
            Self::Playlist => "Playlist",
            Self::Settings => "Settings",
        }
    }

    fn headline(&self) -> &'static str {
        match self {
            Self::Overview => "Wallpaper Studio",
            Self::Wallpapers => "My Wallpapers",
            Self::Shaders => "GPU Shaders",
            Self::Playlist => "Auto-Rotate Playlist",
            Self::Settings => "Engine Settings",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MetricKind {
    Ram,
    Cpu,
    Temp,
}

impl MetricKind {
    const ALL: &'static [MetricKind] = &[MetricKind::Ram, MetricKind::Cpu, MetricKind::Temp];

    fn label(&self) -> &'static str {
        match self {
            Self::Ram => "RAM",
            Self::Cpu => "CPU",
            Self::Temp => "Temp",
        }
    }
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
    SelectMetric(MetricKind),
    GlassTick,
    Noop,
    TelemetryTick,
    Refresh,
    StatusLoaded(Result<DaemonStatus, String>),
    ConfigLoaded(Result<Config, String>),
    ActionResult(Result<String, String>),
    ThumbLoaded {
        key: String,
        handle: Option<img_widget::Handle>,
    },
    FileHovered,
    FileHoverLeft,
    FileDropped(PathBuf),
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
    ApplyPreset(PowerPreset),
    SetFps(u32),
    SetRenderScale(f32),
    SetPlaybackSpeed(f32),
    SetFadeMs(u32),
    SetScale(ScaleMode),
    ToggleHwDecode(bool),
    SetBrightness(f32),
    SetContrast(f32),
    SetSaturation(f32),
    SetDim(f32),
    SetVignette(f32),
    ResetGrading,
    ToggleMute(bool),
    SetVolume(f32),
    ToggleAutoMuteOther(bool),
    ToggleSmartPauseFullscreen(bool),
    ToggleSmartPauseMaximized(bool),
    ToggleSmartPauseBattery(bool),
    ToggleSmartPausePowerSaver(bool),
    ToggleSmartPauseLock(bool),
    ToggleSmartPauseTemp(bool),
    SetMaxTemp(f32),
    ToggleSyncSystemWallpaper(bool),
    DismissToast,
    ExpireToast(u64),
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
    active_metric: MetricKind,
    status: Option<DaemonStatus>,
    config: Config,
    library_items: Vec<LibraryItem>,
    shader_thumbs: HashMap<BuiltinShader, img_widget::Handle>,
    media_thumbs: HashMap<String, img_widget::Handle>,
    custom_shader_thumb: img_widget::Handle,
    pending_thumbs: VecDeque<(String, PathBuf, WallpaperKind)>,
    loading_thumbs: usize,
    ram_history: VecDeque<f32>,
    cpu_history: VecDeque<f32>,
    temp_history: VecDeque<f32>,
    drag_hovering: bool,
    bridge_status: GnomeBridgeStatus,
    install_kind: InstallKind,
    update_state: UpdateState,
    last_synced_gnome_wp: Option<WallpaperSource>,
    search_query: String,
    media_filter: MediaFilter,
    target_monitor: Option<String>,
    toast: Option<String>,
    toast_seq: u64,
    glass_time: f32,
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
            active_metric: MetricKind::Ram,
            status: None,
            config,
            library_items,
            shader_thumbs,
            media_thumbs: HashMap::new(),
            custom_shader_thumb: custom_shader_placeholder(),
            pending_thumbs: VecDeque::new(),
            loading_thumbs: 0,
            ram_history: VecDeque::from(vec![0.0; HISTORY_LEN]),
            cpu_history: VecDeque::from(vec![0.0; HISTORY_LEN]),
            temp_history: VecDeque::from(vec![40.0; HISTORY_LEN]),
            drag_hovering: false,
            bridge_status,
            install_kind: detect_install_kind(),
            update_state: UpdateState::Idle,
            last_synced_gnome_wp: None,
            search_query: String::new(),
            media_filter: MediaFilter::All,
            target_monitor: None,
            toast: None,
            toast_seq: 0,
            glass_time: 0.0,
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

    fn subscription(&self) -> Subscription<Message> {
        let glass = iced::time::every(Duration::from_millis(33)).map(|_| Message::GlassTick);
        let telemetry = iced::time::every(Duration::from_secs(2)).map(|_| Message::TelemetryTick);
        let dnd = iced::event::listen_with(|event, _status, _id| match event {
            Event::Window(window::Event::FileHovered(_)) => Some(Message::FileHovered),
            Event::Window(window::Event::FilesHoveredLeft) => Some(Message::FileHoverLeft),
            Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
            _ => None,
        });
        Subscription::batch([glass, telemetry, dnd])
    }

    fn show_toast(&mut self, msg: impl Into<String>) -> Task<Message> {
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let seq = self.toast_seq;
        self.toast = Some(msg.into());
        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                seq
            },
            Message::ExpireToast,
        )
    }

    fn push_sample(buf: &mut VecDeque<f32>, val: f32) {
        if buf.len() >= HISTORY_LEN {
            buf.pop_front();
        }
        buf.push_back(val);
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
            Message::SelectMetric(m) => {
                self.active_metric = m;
                Task::none()
            }
            Message::GlassTick => {
                let speed = if self.status.is_some() { 0.033 } else { 0.014 };
                self.glass_time = (self.glass_time + speed) % 1000.0;
                Task::none()
            }
            Message::Noop => Task::none(),
            Message::TelemetryTick => Task::perform(fetch_status(), Message::StatusLoaded),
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
            Message::FileHovered => {
                self.drag_hovering = true;
                Task::none()
            }
            Message::FileHoverLeft => {
                self.drag_hovering = false;
                Task::none()
            }
            Message::FileDropped(path) => {
                self.drag_hovering = false;
                match WallpaperSource::from_path(&path) {
                    Ok(source) => {
                        if !self.config.library.contains(&source) {
                            self.config.library.insert(0, source.clone());
                            self.rebuild_library_items();
                        }
                        let mut tasks = self.drain_thumb_tasks();
                        tasks.push(self.apply_wallpaper(source));
                        tasks.push(self.show_toast("Imported & applied dropped wallpaper"));
                        Task::batch(tasks)
                    }
                    Err(err) => self.show_toast(err.to_string()),
                }
            }
            Message::SyncGnomeBridge => {
                let res = install_gnome_bridge_extension();
                Task::done(Message::GnomeBridgeResult(res))
            }
            Message::GnomeBridgeResult(res) => {
                self.bridge_status = check_gnome_bridge_status();
                let msg = match res {
                    Ok(m) => m,
                    Err(e) => e,
                };
                self.show_toast(msg)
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
                match res {
                    Ok(st) => {
                        Self::push_sample(&mut self.ram_history, st.memory_mb);
                        Self::push_sample(&mut self.cpu_history, st.cpu_percent);
                        if let Some(t) = st.cpu_temp_c {
                            Self::push_sample(&mut self.temp_history, t);
                        }
                        if self.toast.as_deref() == Some("Starting engine") {
                            self.toast = None;
                        }
                        if self.config.sync_system_wallpaper
                            && self.last_synced_gnome_wp.as_ref() != Some(&st.active_wallpaper)
                        {
                            self.last_synced_gnome_wp = Some(st.active_wallpaper.clone());
                            sync_task = Task::perform(
                                sync_gnome_wallpaper(st.active_wallpaper.clone()),
                                Message::SystemWallpaperSynced,
                            );
                        }
                        self.status = Some(st);
                    }
                    Err(_) => {
                        Self::push_sample(&mut self.ram_history, 0.0);
                        Self::push_sample(&mut self.cpu_history, 0.0);
                        self.status = None;
                    }
                }
                sync_task
            }
            Message::ConfigLoaded(Ok(cfg)) => {
                self.config = cfg;
                self.rebuild_library_items();
                Task::batch(self.drain_thumb_tasks())
            }
            Message::ConfigLoaded(Err(_)) => Task::none(),
            Message::ActionResult(res) => {
                let toast_task = match res {
                    Ok(msg) => self.show_toast(msg),
                    Err(err) => self.show_toast(err),
                };
                Task::batch([
                    toast_task,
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
                let was_active = self.status.is_some() && *self.active_source() == source;
                self.config.library.retain(|item| item != &source);
                self.config.playlist.items.retain(|item| item != &source);
                self.rebuild_library_items();
                let _ = self.config.save_default();

                if was_active {
                    if let Some(next_wp) = self.config.library.first().cloned() {
                        let apply_task = self.apply_wallpaper(next_wp);
                        let toast = self.show_toast("Removed — switched to next wallpaper");
                        Task::batch([apply_task, toast])
                    } else {
                        // Collection is now empty: stop engine & restore original GNOME wallpaper!
                        self.stop_engine_and_restore("Removed active wallpaper — engine stopped")
                    }
                } else {
                    self.save_and_sync_config("Removed from collection")
                }
            }
            Message::ImportFiles => Task::perform(pick_wallpaper_files(), Message::FilesImported),
            Message::FilesImported(paths) => {
                if paths.is_empty() {
                    return Task::none();
                }
                let mut added = 0usize;
                let mut first_added = None;
                for path in paths {
                    if let Ok(source) = WallpaperSource::from_path(&path)
                        && !self.config.library.contains(&source)
                    {
                        if first_added.is_none() {
                            first_added = Some(source.clone());
                        }
                        self.config.library.insert(0, source);
                        added += 1;
                    }
                }
                self.rebuild_library_items();
                let mut tasks = self.drain_thumb_tasks();
                if added > 0 {
                    let msg = format!(
                        "Imported {added} wallpaper{}",
                        if added == 1 { "" } else { "s" }
                    );
                    if self.status.is_none()
                        && let Some(src) = first_added
                    {
                        tasks.push(self.apply_wallpaper(src));
                    }
                    tasks.push(self.save_and_sync_config(&msg));
                } else {
                    tasks.push(self.show_toast("Selected file(s) already in collection"));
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
                    Ok(_) => self.show_toast("Select a .wgsl or .glsl shader file"),
                    Err(err) => self.show_toast(err.to_string()),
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
                let toast_task = match spawn_daemon_process() {
                    Ok(()) => self.show_toast("Starting engine"),
                    Err(err) => self.show_toast(err),
                };
                Task::batch([
                    toast_task,
                    Task::perform(
                        async {
                            tokio::time::sleep(Duration::from_millis(800)).await;
                            fetch_status().await
                        },
                        Message::StatusLoaded,
                    ),
                ])
            }
            Message::StopDaemon => self.stop_engine_and_restore("Engine stopped"),
            Message::ApplyPreset(preset) => {
                self.config.performance.apply_preset(preset);
                let _ = self.config.save_default();
                Task::perform(
                    send_req(IpcRequest::ApplyPreset { preset }),
                    Message::ActionResult,
                )
            }
            Message::SetFps(fps) => {
                self.config.performance.fps_cap = fps;
                Task::perform(send_req(IpcRequest::SetFps { fps }), Message::ActionResult)
            }
            Message::SetRenderScale(scale) => {
                self.config.performance.render_scale = scale;
                self.push_config()
            }
            Message::SetPlaybackSpeed(speed) => {
                self.config.performance.playback_speed = speed;
                let _ = self.config.save_default();
                Task::perform(
                    send_req(IpcRequest::SetPlaybackSpeed { speed }),
                    Message::ActionResult,
                )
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
            Message::SetBrightness(v) => {
                self.config.grading.brightness = v;
                self.push_grading()
            }
            Message::SetContrast(v) => {
                self.config.grading.contrast = v;
                self.push_grading()
            }
            Message::SetSaturation(v) => {
                self.config.grading.saturation = v;
                self.push_grading()
            }
            Message::SetDim(v) => {
                self.config.grading.dim = v;
                self.push_grading()
            }
            Message::SetVignette(v) => {
                self.config.grading.vignette = v;
                self.push_grading()
            }
            Message::ResetGrading => {
                self.config.grading = VisualGradingConfig::default();
                self.push_grading()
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
            Message::ToggleSmartPauseTemp(v) => {
                self.config.smart_pause.pause_on_high_temp = v;
                self.push_config()
            }
            Message::SetMaxTemp(t) => {
                self.config.smart_pause.max_cpu_temp_c = t;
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
            Message::SystemWallpaperSynced(res) => match res {
                Ok(msg) if self.active_tab == NavTab::Settings => self.show_toast(msg),
                Err(err) => self.show_toast(err),
                _ => Task::none(),
            },
            Message::DismissToast => {
                self.toast = None;
                Task::none()
            }
            Message::ExpireToast(seq) => {
                if self.toast_seq == seq {
                    self.toast = None;
                }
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
            Message::UpdateInstalled(res) => match res {
                Ok(msg) => {
                    self.update_state = UpdateState::Installed(msg.clone());
                    self.show_toast(msg)
                }
                Err(err) => {
                    self.update_state = UpdateState::Error(err.clone());
                    self.show_toast(err)
                }
            },
            Message::OpenReleaseUrl(url) => {
                open_url_in_browser(&url);
                Task::none()
            }
            Message::RestartAfterUpdate => Task::perform(
                async {
                    let _ = IpcClient::default().send(&IpcRequest::Shutdown).await;
                    tokio::time::sleep(Duration::from_millis(250)).await;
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

    fn stop_engine_and_restore(&mut self, msg: &str) -> Task<Message> {
        self.status = None;
        self.last_synced_gnome_wp = None;
        let toast_task = self.show_toast(msg);
        Task::batch([
            toast_task,
            Task::perform(
                async {
                    let _ = send_req(IpcRequest::Shutdown).await;
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    let _ = std::process::Command::new("pkill")
                        .args(["-x", "lumerustd"])
                        .status();
                    fetch_status().await
                },
                Message::StatusLoaded,
            ),
            Task::perform(restore_gnome_wallpaper(), Message::SystemWallpaperSynced),
        ])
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
                Ok(()) => tasks.push(self.show_toast("Starting engine")),
                Err(err) => tasks.push(self.show_toast(err)),
            }
            tasks.push(Task::perform(
                async {
                    tokio::time::sleep(Duration::from_millis(800)).await;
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

    fn push_grading(&self) -> Task<Message> {
        let _ = self.config.save_default();
        let grading = self.config.grading;
        Task::perform(
            async move {
                let _ = send_req(IpcRequest::SetGrading { grading }).await;
            },
            |_| Message::Noop,
        )
    }

    fn save_and_sync_config(&mut self, toast_msg: &str) -> Task<Message> {
        let _ = self.config.save_default();
        let toast_task = self.show_toast(toast_msg);
        if self.status.is_some() {
            let cfg = self.config.clone();
            Task::batch([
                toast_task,
                Task::perform(
                    async move {
                        let _ = send_req(IpcRequest::UpdateConfig { config: cfg }).await;
                    },
                    |_| Message::Refresh,
                ),
            ])
        } else {
            toast_task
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
            sp.pause_on_high_temp,
        ]
        .into_iter()
        .filter(|&b| b)
        .count()
    }

    fn view(&self) -> Element<'_, Message> {
        let shell_row = row![self.view_sidebar(), self.view_workspace()]
            .spacing(10)
            .height(Length::Fill)
            .width(Length::Fill);

        let foreground = container(shell_row)
            .padding(10)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::shell_style);

        stack![
            liquid_glass_backdrop(self.glass_time, self.status.is_some()),
            foreground
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let brand = row![
            brand_logo_mark(28.0),
            column![
                text("LumeRust").size(15).color(theme::TEXT_PRIMARY),
                text("Liquid Studio").size(10).color(theme::TEXT_MUTED),
            ]
            .spacing(1),
            Space::with_width(Length::Fill),
            container(
                text(format!("v{CURRENT_VERSION}"))
                    .size(10)
                    .color(theme::ACCENT_DARK)
            )
            .padding([3, 7])
            .style(theme::white_pill_badge),
        ]
        .spacing(9)
        .padding([4, 4])
        .align_y(Alignment::Center);

        let menu_section = column![
            container(text("Menu").size(11).color(theme::TEXT_MUTED)).padding([0, 10]),
            Space::with_height(4),
            self.nav_btn("Dashboard", IconKind::Dashboard, NavTab::Overview, None),
            self.nav_btn(
                "Wallpapers",
                IconKind::Wallpapers,
                NavTab::Wallpapers,
                (!self.library_items.is_empty()).then_some(self.library_items.len()),
            ),
            self.nav_btn(
                "Shaders",
                IconKind::Shaders,
                NavTab::Shaders,
                Some(builtin_shaders().len()),
            ),
            self.nav_btn(
                "Playlist",
                IconKind::Playlist,
                NavTab::Playlist,
                (!self.config.playlist.items.is_empty())
                    .then_some(self.config.playlist.items.len()),
            ),
        ]
        .spacing(4);

        let system_section = column![
            container(text("System").size(11).color(theme::TEXT_MUTED)).padding([0, 10]),
            Space::with_height(4),
            self.nav_btn("Settings", IconKind::Settings, NavTab::Settings, None),
        ]
        .spacing(4);

        let spotlight = if let Some(ref st) = self.status {
            let mem_str = if st.memory_mb > 0.1 {
                format!("{:.1} MB", st.memory_mb)
            } else {
                "Active".to_string()
            };
            let btn_icon = if st.paused {
                IconKind::Play
            } else {
                IconKind::Pause
            };
            container(
                column![
                    row![
                        text(if st.paused { "Paused" } else { "Live" })
                            .size(12)
                            .color(theme::TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        container(text(mem_str).size(10).color(theme::ACCENT_DARK))
                            .padding([2, 7])
                            .style(theme::white_pill_badge),
                    ]
                    .align_y(Alignment::Center),
                    text(format!("{} · tray active", st.backend))
                        .size(10)
                        .color(theme::TEXT_MUTED),
                    Space::with_height(6),
                    button(
                        row![
                            icon(btn_icon, 12.0, theme::TEXT_PRIMARY),
                            text(if st.paused { "Resume" } else { "Pause" }).size(12),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .padding([8, 12])
                    .style(theme::tonal_button)
                    .on_press(Message::TogglePause),
                ]
                .spacing(4),
            )
            .padding(14)
            .width(Length::Fill)
            .style(theme::spotlight_card_style)
        } else {
            container(
                column![
                    row![
                        text("Engine Off").size(12).color(theme::TEXT_SECONDARY),
                        Space::with_width(Length::Fill),
                        container(text("0 MB").size(10).color(theme::TEXT_SECONDARY))
                            .padding([2, 7])
                            .style(theme::subtle_pill_badge),
                    ]
                    .align_y(Alignment::Center),
                    text("Idle in background")
                        .size(11)
                        .color(theme::TEXT_MUTED),
                    Space::with_height(6),
                    button(
                        row![
                            icon(IconKind::Play, 12.0, theme::ACCENT_DARK),
                            text("Start engine").size(12),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .padding([8, 12])
                    .style(theme::primary_button)
                    .on_press(Message::StartDaemon),
                ]
                .spacing(4),
            )
            .padding(14)
            .width(Length::Fill)
            .style(theme::spotlight_card_style)
        };

        container(
            column![
                brand,
                Space::with_height(18),
                menu_section,
                Space::with_height(16),
                system_section,
                Space::with_height(Length::Fill),
                spotlight,
            ]
            .height(Length::Fill),
        )
        .width(204)
        .height(Length::Fill)
        .padding(12)
        .style(theme::glass_chrome_style)
        .into()
    }

    fn nav_btn(
        &self,
        label: &'static str,
        ic: IconKind,
        tab: NavTab,
        count: Option<usize>,
    ) -> Element<'_, Message> {
        let active = self.active_tab == tab;
        let ic_col = if active {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_MUTED
        };
        let mut r = row![icon(ic, 14.0, ic_col), text(label).size(13)]
            .spacing(10)
            .align_y(Alignment::Center);
        if let Some(c) = count {
            let pill = if active {
                container(text(c.to_string()).size(10).color(theme::ACCENT_DARK))
                    .padding([2, 7])
                    .style(theme::white_pill_badge)
            } else {
                container(text(c.to_string()).size(10).color(theme::TEXT_SECONDARY))
                    .padding([2, 7])
                    .style(theme::subtle_pill_badge)
            };
            r = r.push(Space::with_width(Length::Fill)).push(pill);
        }
        button(r)
            .width(Length::Fill)
            .padding([9, 12])
            .style(theme::nav_button(active))
            .on_press(Message::SelectTab(tab))
            .into()
    }

    fn view_workspace(&self) -> Element<'_, Message> {
        // PINNED TOP BAR (stays anchored while content scrolls below!)
        let breadcrumb = row![
            text("LumeRust").size(11).color(theme::TEXT_MUTED),
            text("/").size(11).color(theme::TEXT_MUTED),
            text(self.active_tab.breadcrumb())
                .size(11)
                .color(theme::TEXT_PRIMARY),
        ]
        .spacing(6);

        let pinned_header = container(
            row![
                column![
                    breadcrumb,
                    Space::with_height(2),
                    text(self.active_tab.headline())
                        .size(21)
                        .color(theme::TEXT_PRIMARY),
                ]
                .spacing(0),
                Space::with_width(Length::Fill),
                text_input("Search", &self.search_query)
                    .on_input(Message::SearchChanged)
                    .padding([8, 14])
                    .style(theme::mono_input)
                    .width(180),
                button(icon(IconKind::Refresh, 14.0, theme::TEXT_SECONDARY))
                    .padding([9, 11])
                    .style(theme::tonal_button)
                    .on_press(Message::Refresh),
                button(
                    row![
                        icon(IconKind::Plus, 13.0, theme::ACCENT_DARK),
                        text("Import").size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([8, 16])
                .style(theme::primary_button)
                .on_press(Message::ImportFiles),
            ]
            .spacing(8)
            .align_y(Alignment::End),
        )
        .padding(Padding {
            top: 14.0,
            right: 20.0,
            bottom: 14.0,
            left: 20.0,
        })
        .width(Length::Fill)
        .style(theme::glass_chrome_style);

        // Scrollable workspace body
        let mut body = column![].spacing(14);

        if self.drag_hovering {
            body = body.push(
                container(
                    text("Drop video, GIF, image, or .wgsl file anywhere to import and play")
                        .size(13)
                        .color(theme::TEXT_PRIMARY),
                )
                .padding([12, 16])
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .style(theme::notice_style),
            );
        }

        if matches!(
            self.bridge_status,
            GnomeBridgeStatus::Missing | GnomeBridgeStatus::NeedsReloginOrEnable
        ) {
            let msg = match self.bridge_status {
                GnomeBridgeStatus::Missing => {
                    "GNOME Bridge not installed — click Sync extension so wallpapers sit behind icons"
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
                            .style(theme::tonal_button)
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
                        button(icon(IconKind::Close, 12.0, theme::TEXT_MUTED))
                            .padding([4, 6])
                            .style(theme::ghost_button)
                            .on_press(Message::DismissToast),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .width(Length::Fill)
                .style(theme::notice_style),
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

        let scroll_area = scrollable(body.padding(Padding {
            top: 4.0,
            right: 24.0,
            bottom: 22.0,
            left: 24.0,
        }))
        .style(theme::mono_scrollable)
        .height(Length::Fill)
        .width(Length::Fill);

        container(column![pinned_header, scroll_area].height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::workspace_style)
            .into()
    }

    fn view_overview(&self) -> Element<'_, Message> {
        let left_col = column![
            row![
                container(self.view_hero_stage_card()).width(Length::FillPortion(1)),
                container(self.view_telemetry_chart_card()).width(Length::FillPortion(1)),
            ]
            .spacing(14),
            self.view_collection_panel(true),
        ]
        .spacing(14)
        .width(Length::FillPortion(7));

        let right_col = column![
            self.view_quick_shaders_rail(),
            self.view_engine_detail_card(),
        ]
        .spacing(14)
        .width(Length::FillPortion(4));

        row![left_col, right_col].spacing(14).into()
    }

    fn view_hero_stage_card(&self) -> Element<'_, Message> {
        let active = self.active_source();
        let preview: Element<'_, Message> = if let Some(handle) = self.preview_for_source(active) {
            container(
                img_widget(handle)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover),
            )
            .width(Length::Fill)
            .height(104)
            .style(theme::thumb_frame_style)
            .clip(true)
            .into()
        } else {
            container(text("No preview").size(11).color(theme::TEXT_MUTED))
                .width(Length::Fill)
                .height(104)
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Center)
                .style(theme::thumb_frame_style)
                .into()
        };

        let title = truncate_label(&clean_source_title(active), 22);
        let subtitle = format!(
            "{} · {} fps · {:.0}%",
            source_kind_label(active),
            self.config.performance.fps_cap,
            self.config.performance.render_scale * 100.0
        );

        let active_preset = self.config.performance.active_preset();
        let mut preset_row = row![].spacing(3);
        for preset in PowerPreset::ALL {
            preset_row = preset_row.push(
                button(
                    text(preset.label())
                        .size(11)
                        .width(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center),
                )
                .width(Length::FillPortion(1))
                .padding([5, 6])
                .style(theme::tab_button(active_preset == Some(*preset)))
                .on_press(Message::ApplyPreset(*preset)),
            );
        }
        let preset_tray = container(preset_row)
            .padding(3)
            .width(Length::Fill)
            .style(theme::segmented_tray_style);

        let (cta_label, cta_msg) = if self.library_items.is_empty() {
            ("Import wallpaper", Message::ImportFiles)
        } else if self.status.is_some() {
            let label = if self.status.as_ref().is_some_and(|s| s.paused) {
                "Resume playback"
            } else {
                "Pause playback"
            };
            (label, Message::TogglePause)
        } else {
            ("Start engine", Message::StartDaemon)
        };

        container(
            column![
                preview,
                Space::with_height(4),
                text(title).size(15).color(theme::TEXT_PRIMARY),
                text(subtitle).size(11).color(theme::TEXT_SECONDARY),
                preset_tray,
                button(
                    text(cta_label)
                        .size(12)
                        .width(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center)
                )
                .width(Length::Fill)
                .padding([9, 14])
                .style(theme::primary_button)
                .on_press(cta_msg),
            ]
            .spacing(6),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
    }

    fn view_telemetry_chart_card(&self) -> Element<'_, Message> {
        let mut metric_row = row![].spacing(2);
        for m in MetricKind::ALL {
            metric_row = metric_row.push(
                button(text(m.label()).size(10))
                    .padding([4, 9])
                    .style(theme::tab_button(self.active_metric == *m))
                    .on_press(Message::SelectMetric(*m)),
            );
        }
        let metric_tabs = container(metric_row)
            .padding(3)
            .style(theme::segmented_tray_style);

        let is_live = self.status.is_some();
        let (samples, max_val, big_val, pill_val) = match self.active_metric {
            MetricKind::Ram => {
                let latest = self.status.as_ref().map(|s| s.memory_mb).unwrap_or(0.0);
                let vec: Vec<f32> = self.ram_history.iter().copied().collect();
                let max = vec.iter().copied().fold(80.0_f32, f32::max) * 1.15;
                (
                    vec,
                    max,
                    format!("{latest:.1} MB"),
                    if self.config.performance.hardware_decode {
                        "VA-API".to_string()
                    } else {
                        "PSS".to_string()
                    },
                )
            }
            MetricKind::Cpu => {
                let latest = self.status.as_ref().map(|s| s.cpu_percent).unwrap_or(0.0);
                let vec: Vec<f32> = self.cpu_history.iter().copied().collect();
                let max = vec.iter().copied().fold(40.0_f32, f32::max) * 1.2;
                (
                    vec,
                    max,
                    format!("{latest:.1}%"),
                    format!("{} fps", self.config.performance.fps_cap),
                )
            }
            MetricKind::Temp => {
                let latest = self
                    .status
                    .as_ref()
                    .and_then(|s| s.cpu_temp_c)
                    .or_else(|| self.temp_history.back().copied())
                    .unwrap_or(0.0);
                let vec: Vec<f32> = self.temp_history.iter().copied().collect();
                let pill = if self.config.smart_pause.pause_on_high_temp {
                    format!("Max {:.0}C", self.config.smart_pause.max_cpu_temp_c)
                } else {
                    "Sensor".to_string()
                };
                (vec, 95.0, format!("{latest:.0}°C"), pill)
            }
        };

        container(
            column![
                row![
                    text("Engine Metrics").size(15).color(theme::TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    metric_tabs,
                ]
                .align_y(Alignment::Center),
                Space::with_height(8),
                telemetry_chart(samples, max_val, is_live),
                Space::with_height(8),
                row![
                    text(big_val).size(22).color(theme::TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    container(text(pill_val).size(10).color(theme::ACCENT_DARK))
                        .padding([4, 10])
                        .style(theme::white_pill_badge),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(4),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
    }

    fn view_quick_shaders_rail(&self) -> Element<'_, Message> {
        let active_wp = self.active_source();
        let mut stack = column![
            row![
                text("Built-in Shaders").size(15).color(theme::TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                button(
                    row![
                        text("View all").size(11),
                        icon(IconKind::ChevronRight, 11.0, theme::TEXT_SECONDARY),
                    ]
                    .spacing(3)
                    .align_y(Alignment::Center),
                )
                .padding([3, 6])
                .style(theme::ghost_button)
                .on_press(Message::SelectTab(NavTab::Shaders)),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(10);

        for info in builtin_shaders() {
            let is_active = matches!(
                active_wp,
                WallpaperSource::BuiltinShader { shader } if *shader == info.shader
            );

            let mini_thumb: Element<'_, Message> =
                if let Some(handle) = self.shader_thumbs.get(&info.shader) {
                    container(
                        img_widget(handle.clone())
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .content_fit(ContentFit::Cover),
                    )
                    .width(46)
                    .height(34)
                    .style(theme::thumb_frame_style)
                    .clip(true)
                    .into()
                } else {
                    Space::with_width(46).into()
                };

            let action_btn = if is_active {
                button(text("Active").size(11))
                    .padding([6, 12])
                    .style(theme::primary_button)
                    .on_press(Message::ApplyShader(info.shader))
            } else {
                button(text("Apply").size(11))
                    .padding([6, 12])
                    .style(theme::tonal_button)
                    .on_press(Message::ApplyShader(info.shader))
            };

            let item_card = container(
                row![
                    mini_thumb,
                    column![
                        text(info.name).size(13).color(theme::TEXT_PRIMARY),
                        text("WGSL · GPU").size(11).color(theme::TEXT_MUTED),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                    action_btn,
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([10, 12])
            .width(Length::Fill)
            .style(theme::card_style);

            stack = stack.push(item_card);
        }

        stack.into()
    }

    fn view_engine_detail_card(&self) -> Element<'_, Message> {
        let monitors = self
            .status
            .as_ref()
            .map(|s| s.monitors.join(", "))
            .unwrap_or_else(|| "Primary".to_string());
        let rules = self.active_pause_rules_count();
        let temp_str = self
            .status
            .as_ref()
            .and_then(|s| s.cpu_temp_c)
            .map(|t| format!("{t:.0}°C"))
            .unwrap_or_else(|| "--".to_string());

        let left_btn = if self.status.is_some() {
            button(
                text("Stop")
                    .size(12)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::FillPortion(1))
            .padding([9, 10])
            .style(theme::tonal_button)
            .on_press(Message::StopDaemon)
        } else {
            button(
                text("Start")
                    .size(12)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::FillPortion(1))
            .padding([9, 10])
            .style(theme::tonal_button)
            .on_press(Message::StartDaemon)
        };

        let right_btn = button(
            text("Sync GNOME")
                .size(12)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .width(Length::FillPortion(1))
        .padding([9, 10])
        .style(theme::primary_button)
        .on_press(Message::SyncGnomeBackdropNow);

        container(
            column![
                text("Engine Control").size(15).color(theme::TEXT_PRIMARY),
                text(
                    self.status
                        .as_ref()
                        .map(|s| s.backend.as_str())
                        .unwrap_or("GNOME Wayland")
                )
                .size(11)
                .color(theme::TEXT_MUTED),
                Space::with_height(6),
                spec_row("Display", monitors),
                spec_row(
                    "Speed",
                    format!("{:.2}x", self.config.performance.playback_speed),
                ),
                spec_row("CPU Temp", temp_str),
                spec_row("Auto-Pause", format!("{rules}/6 rules")),
                Space::with_height(8),
                row![left_btn, right_btn].spacing(8),
            ]
            .spacing(6),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
    }

    fn view_collection_panel(&self, compact_overview: bool) -> Element<'_, Message> {
        let mut filter_row = row![].spacing(2);
        for f in MediaFilter::ALL {
            filter_row = filter_row.push(
                button(text(f.label()).size(11))
                    .padding([5, 10])
                    .style(theme::tab_button(self.media_filter == *f))
                    .on_press(Message::FilterChanged(*f)),
            );
        }
        let filter_tabs = container(filter_row)
            .padding(3)
            .style(theme::segmented_tray_style);

        let header = row![
            text("Wallpapers").size(15).color(theme::TEXT_PRIMARY),
            Space::with_width(8),
            filter_tabs,
            Space::with_width(Length::Fill),
            button(
                row![
                    icon(IconKind::Folder, 12.0, theme::TEXT_SECONDARY),
                    text("Folder").size(11),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .style(theme::tonal_button)
            .on_press(Message::ImportFolder),
        ]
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

        let body: Element<'_, Message> = if self.library_items.is_empty() {
            container(
                column![
                    text("No wallpapers imported yet")
                        .size(14)
                        .color(theme::TEXT_PRIMARY),
                    text("Drag & drop MP4, WebM, GIF, PNG, JPG, or WGSL files here — or import manually")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    Space::with_height(8),
                    row![
                        button(
                            row![
                                icon(IconKind::Plus, 12.0, theme::ACCENT_DARK),
                                text("Import files").size(12),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .padding([8, 16])
                        .style(theme::primary_button)
                        .on_press(Message::ImportFiles),
                        button(
                            row![
                                icon(IconKind::Folder, 12.0, theme::TEXT_PRIMARY),
                                text("Import folder").size(12),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .padding([8, 14])
                        .style(theme::tonal_button)
                        .on_press(Message::ImportFolder),
                    ]
                    .spacing(10),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .padding(Padding::from([26, 20]))
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .style(theme::dropzone_style)
            .into()
        } else if filtered.is_empty() {
            container(
                text("No wallpapers match your current filter")
                    .size(13)
                    .color(theme::TEXT_MUTED),
            )
            .padding(24)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .into()
        } else {
            let slice: Vec<&LibraryItem> = if compact_overview {
                filtered.into_iter().take(6).collect()
            } else {
                filtered
            };
            self.view_wallpaper_grid(&slice, if compact_overview { 2 } else { 3 })
        };

        container(column![header, body].spacing(14))
            .padding(16)
            .width(Length::Fill)
            .style(theme::card_style)
            .into()
    }

    fn view_wallpapers(&self) -> Element<'_, Message> {
        self.view_collection_panel(false)
    }

    fn view_wallpaper_grid(&self, items: &[&LibraryItem], cols: usize) -> Element<'_, Message> {
        let active_wp = self.active_source();
        let mut rows_col = column![].spacing(12);

        for chunk in items.chunks(cols) {
            let mut r = row![].spacing(12);
            for item in chunk {
                let is_active = *active_wp == item.source;
                let spec = if is_active {
                    format!("Active · {}", item.ext)
                } else {
                    format!("{} · {}", item.ext, item.size_label)
                };
                let title = truncate_label(&strip_extension(&item.name), 22);
                let thumb = self.preview_for_source(&item.source);

                let thumb_view: Element<'_, Message> = if let Some(handle) = thumb {
                    container(
                        img_widget(handle)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .content_fit(ContentFit::Cover),
                    )
                    .width(Length::Fill)
                    .height(122)
                    .style(theme::thumb_frame_style)
                    .clip(true)
                    .into()
                } else {
                    container(text(item.ext.clone()).size(11).color(theme::TEXT_MUTED))
                        .width(Length::Fill)
                        .height(122)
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
                    button(icon(IconKind::Plus, 12.0, theme::TEXT_SECONDARY))
                        .width(26)
                        .height(26)
                        .padding(7)
                        .style(theme::icon_button)
                        .on_press(Message::AddSourceToPlaylist(item.source.clone())),
                    button(icon(IconKind::Close, 11.0, theme::TEXT_SECONDARY))
                        .width(26)
                        .height(26)
                        .padding(7)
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
            for _ in chunk.len()..cols {
                r = r.push(Space::with_width(Length::FillPortion(1)));
            }
            rows_col = rows_col.push(r);
        }

        rows_col.into()
    }

    fn view_shaders(&self) -> Element<'_, Message> {
        let active_wp = self.active_source();
        let mut list = column![
            row![
                text("Real-time WGSL shaders running on wgpu")
                    .size(13)
                    .color(theme::TEXT_SECONDARY),
                Space::with_width(Length::Fill),
                button(text("Load custom .wgsl").size(12))
                    .padding([8, 16])
                    .style(theme::tonal_button)
                    .on_press(Message::BrowseCustomShader),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12);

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
                    .width(220)
                    .height(124)
                    .style(theme::thumb_frame_style)
                    .clip(true)
                    .into()
                } else {
                    Space::with_width(220).into()
                };

            let card_body = row![
                preview,
                column![
                    row![
                        text(info.name).size(16).color(theme::TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        if is_active {
                            container(text("Active").size(10).color(theme::ACCENT_DARK))
                                .padding([3, 9])
                                .style(theme::white_pill_badge)
                        } else {
                            container(text("WGSL").size(10).color(theme::TEXT_SECONDARY))
                                .padding([3, 9])
                                .style(theme::subtle_pill_badge)
                        },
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
                            .style(theme::tonal_button)
                            .on_press(Message::AddShaderToPlaylist(info.shader)),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(6)
                .height(124)
                .width(Length::Fill),
            ]
            .spacing(16)
            .align_y(Alignment::Center);

            list = list.push(
                button(card_body)
                    .width(Length::Fill)
                    .padding(14)
                    .style(theme::tile_button(is_active))
                    .on_press(Message::ApplyShader(info.shader)),
            );
        }

        list.into()
    }

    fn view_playlist(&self) -> Element<'_, Message> {
        let mut interval_tabs = row![].spacing(4);
        for mins in [5u64, 15, 30, 60] {
            interval_tabs = interval_tabs.push(
                button(text(format!("{mins}m")).size(12))
                    .padding([6, 12])
                    .style(theme::tab_button(
                        self.config.playlist.interval_minutes == mins,
                    ))
                    .on_press(Message::SetPlaylistInterval(mins)),
            );
        }

        let controls = container(
            row![
                toggler(self.config.playlist.enabled)
                    .label("Auto-rotate")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::TogglePlaylist),
                Space::with_width(20),
                toggler(self.config.playlist.shuffle)
                    .label("Shuffle")
                    .style(theme::mono_toggler)
                    .on_toggle(Message::ToggleShuffle),
                Space::with_width(Length::Fill),
                interval_tabs,
                Space::with_width(12),
                button(text("Prev").size(12))
                    .padding([7, 12])
                    .style(theme::tonal_button)
                    .on_press(Message::PlaylistPrev),
                button(text("Next").size(12))
                    .padding([7, 14])
                    .style(theme::primary_button)
                    .on_press(Message::PlaylistNext),
                button(text("Clear").size(12))
                    .padding([7, 10])
                    .style(theme::ghost_button)
                    .on_press(Message::PlaylistClear),
            ]
            .spacing(8)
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
                            container(
                                text(source_kind_label(item))
                                    .size(10)
                                    .color(theme::TEXT_SECONDARY)
                            )
                            .padding([2, 8])
                            .style(theme::subtle_pill_badge),
                            Space::with_width(Length::Fill),
                            button(text("Play").size(12))
                                .padding([6, 12])
                                .style(theme::tonal_button)
                                .on_press(Message::ApplySource(item.clone())),
                            button(text("Remove").size(12))
                                .padding([6, 10])
                                .style(theme::ghost_button)
                                .on_press(Message::PlaylistRemoveAt(idx)),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .padding([12, 16])
                    .width(Length::Fill)
                    .style(theme::card_style),
                );
            }
        }

        column![controls, list].spacing(14).into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let active_preset = self.config.performance.active_preset();
        let mut preset_row = row![].spacing(4);
        for p in PowerPreset::ALL {
            let is_active = active_preset == Some(*p);
            preset_row = preset_row.push(
                button(
                    column![
                        text(p.label()).size(12),
                        text(p.detail()).size(10).color(if is_active {
                            iced::Color::from_rgba(0.035, 0.035, 0.047, 0.72)
                        } else {
                            theme::TEXT_MUTED
                        }),
                    ]
                    .spacing(1),
                )
                .padding([6, 12])
                .style(theme::tab_button(is_active))
                .on_press(Message::ApplyPreset(*p)),
            );
        }
        let preset_tabs = container(preset_row)
            .padding(3)
            .style(theme::segmented_tray_style);

        let mut res_row = row![].spacing(3);
        for (lbl, scale) in [("50% Eco", 0.5_f32), ("75% Bal", 0.75_f32), ("100% Native", 1.0_f32)] {
            let active = (self.config.performance.render_scale - scale).abs() < 0.03;
            res_row = res_row.push(
                button(text(lbl).size(12))
                    .padding([6, 12])
                    .style(theme::tab_button(active))
                    .on_press(Message::SetRenderScale(scale)),
            );
        }
        let res_tabs = container(res_row)
            .padding(3)
            .style(theme::segmented_tray_style);

        let mut speed_row = row![].spacing(3);
        for spd in [0.5_f32, 0.75, 1.0, 1.5] {
            let active = (self.config.performance.playback_speed - spd).abs() < 0.03;
            speed_row = speed_row.push(
                button(text(format!("{spd}x")).size(12))
                    .padding([6, 11])
                    .style(theme::tab_button(active))
                    .on_press(Message::SetPlaybackSpeed(spd)),
            );
        }
        let speed_tabs = container(speed_row)
            .padding(3)
            .style(theme::segmented_tray_style);

        let mut scale_row = row![].spacing(3);
        for mode in ScaleMode::ALL {
            scale_row = scale_row.push(
                button(text(mode.label()).size(12))
                    .padding([6, 12])
                    .style(theme::tab_button(
                        self.config.performance.scale_mode == *mode,
                    ))
                    .on_press(Message::SetScale(*mode)),
            );
        }
        let scale_tabs = container(scale_row)
            .padding(3)
            .style(theme::segmented_tray_style);

        let mut monitor_row = row![
            button(text("All").size(12))
                .padding([6, 12])
                .style(theme::tab_button(self.target_monitor.is_none()))
                .on_press(Message::SelectMonitor(None))
        ]
        .spacing(3);
        if let Some(ref st) = self.status {
            for mon in &st.monitors {
                let selected = self.target_monitor.as_deref() == Some(mon.as_str());
                monitor_row = monitor_row.push(
                    button(text(mon).size(12))
                        .padding([6, 12])
                        .style(theme::tab_button(selected))
                        .on_press(Message::SelectMonitor(Some(mon.clone()))),
                );
            }
        }
        let monitor_tabs = container(monitor_row)
            .padding(3)
            .style(theme::segmented_tray_style);

        let rendering_card = container(
            column![
                text("Performance & Rendering")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
                row![
                    text("Power preset").size(13).color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    preset_tabs,
                ]
                .align_y(Alignment::Center),
                row![
                    text("Adaptive decode resolution")
                        .size(13)
                        .color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    res_tabs,
                ]
                .align_y(Alignment::Center),
                row![
                    text("Playback speed")
                        .size(13)
                        .color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    speed_tabs,
                ]
                .align_y(Alignment::Center),
                row![
                    text(format!("Frame rate cap · {} fps", self.config.performance.fps_cap))
                        .size(13)
                        .color(theme::TEXT_SECONDARY),
                    Space::with_width(16),
                    slider(15..=60, self.config.performance.fps_cap, Message::SetFps)
                        .style(theme::mono_slider)
                        .width(Length::Fill),
                ]
                .align_y(Alignment::Center),
                row![
                    text("Scale mode").size(13).color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    scale_tabs,
                ]
                .align_y(Alignment::Center),
                row![
                    text("Target monitor").size(13).color(theme::TEXT_SECONDARY),
                    Space::with_width(Length::Fill),
                    monitor_tabs,
                ]
                .align_y(Alignment::Center),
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
                setting_toggle_row(
                    "Hardware video decode",
                    "Prefer VA-API / NVDEC; static PNG/JPG wallpapers use 0% CPU Zero-FPS idle",
                    self.config.performance.hardware_decode,
                    Message::ToggleHwDecode,
                ),
            ]
            .spacing(14),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card_style);

        let grading_card = container(
            column![
                row![
                    column![
                        text("GPU Visual Grading")
                            .size(15)
                            .color(theme::TEXT_PRIMARY),
                        text("Real-time wgpu post-processing — zero extra CPU cost")
                            .size(11)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(2),
                    Space::with_width(Length::Fill),
                    button(text("Reset").size(12))
                        .padding([6, 12])
                        .style(theme::tonal_button)
                        .on_press(Message::ResetGrading),
                ]
                .align_y(Alignment::Center),
                grading_slider_row(
                    "Brightness",
                    format!("{:.0}%", self.config.grading.brightness * 100.0),
                    0.4..=1.5,
                    self.config.grading.brightness,
                    0.05_f32,
                    Message::SetBrightness,
                ),
                grading_slider_row(
                    "Contrast",
                    format!("{:.0}%", self.config.grading.contrast * 100.0),
                    0.5..=1.5,
                    self.config.grading.contrast,
                    0.05_f32,
                    Message::SetContrast,
                ),
                grading_slider_row(
                    "Saturation",
                    format!("{:.0}%", self.config.grading.saturation * 100.0),
                    0.0..=1.8,
                    self.config.grading.saturation,
                    0.05_f32,
                    Message::SetSaturation,
                ),
                grading_slider_row(
                    "Icon Dimming",
                    format!("{:.0}%", self.config.grading.dim * 100.0),
                    0.0..=0.7,
                    self.config.grading.dim,
                    0.05_f32,
                    Message::SetDim,
                ),
                grading_slider_row(
                    "Vignette",
                    format!("{:.0}%", self.config.grading.vignette * 100.0),
                    0.0..=1.0,
                    self.config.grading.vignette,
                    0.05_f32,
                    Message::SetVignette,
                ),
            ]
            .spacing(12),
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
                text("Smart Auto-Pause").size(15).color(theme::TEXT_PRIMARY),
                setting_toggle_row(
                    "Fullscreen app",
                    "Pause & release video decoder while a game or video is fullscreen",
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
                setting_toggle_row(
                    "Thermal protection",
                    "Pause when CPU temperature exceeds threshold (5°C cooldown hysteresis)",
                    self.config.smart_pause.pause_on_high_temp,
                    Message::ToggleSmartPauseTemp,
                ),
                row![
                    text(format!(
                        "Max CPU temperature · {:.0}°C",
                        self.config.smart_pause.max_cpu_temp_c
                    ))
                    .size(13)
                    .color(theme::TEXT_SECONDARY),
                    Space::with_width(16),
                    slider(
                        60.0..=90.0,
                        self.config.smart_pause.max_cpu_temp_c,
                        Message::SetMaxTemp
                    )
                    .step(1.0_f32)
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

        let desktop_card = container(
            column![
                text("Desktop Integration")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
                setting_toggle_row(
                    "Match GNOME Overview & Lock Screen",
                    "Sync a still frame while engine runs; restores your original wallpaper on Stop",
                    self.config.sync_system_wallpaper,
                    Message::ToggleSyncSystemWallpaper,
                ),
                row![
                    text("Refresh GNOME backdrop manually")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    Space::with_width(Length::Fill),
                    button(text("Sync backdrop").size(12))
                        .padding([7, 14])
                        .style(theme::tonal_button)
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
                "Version v{CURRENT_VERSION} · {}",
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
                        .padding([7, 14])
                        .style(theme::tonal_button)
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
            rendering_card,
            grading_card,
            audio_card,
            pause_card,
            desktop_card,
            updates_card
        ]
        .spacing(14)
        .into()
    }
}

fn grading_slider_row<'a>(
    label: &'a str,
    val_text: String,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    on_change: fn(f32) -> Message,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(12)
            .color(theme::TEXT_SECONDARY)
            .width(Length::Fixed(104.0)),
        slider(range, value, on_change)
            .step(step)
            .style(theme::mono_slider)
            .width(Length::Fill),
        container(
            text(val_text)
                .size(11)
                .color(theme::TEXT_PRIMARY)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .width(Length::Fixed(52.0))
        .padding([4, 6])
        .style(theme::value_pill_style),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn spec_row<'a>(label: &'a str, value: String) -> Element<'a, Message> {
    row![
        text(label).size(12).color(theme::TEXT_MUTED),
        Space::with_width(Length::Fill),
        text(value).size(12).color(theme::TEXT_PRIMARY),
    ]
    .align_y(Alignment::Center)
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
