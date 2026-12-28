mod backend;
mod renderer;
mod smart_pause;
mod tray;

use anyhow::Result;
use backend::{BackendKind, DisplayBackend, detect_backend};
use lumerust_core::{
    Config, DaemonStatus, IpcRequest, IpcResponse, PlaylistController, ScaleMode,
    VisualGradingConfig, WallpaperSource, socket_path,
};
use renderer::LumeRenderer;
use smart_pause::{PauseSignals, run_smart_pause_watcher};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;
use tracing::{error, info, warn};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

#[derive(Debug, Clone)]
enum DaemonEvent {
    ApplyWallpaper {
        source: WallpaperSource,
        monitor: Option<String>,
    },
    ApplyScale(ScaleMode),
    ApplyGrading(VisualGradingConfig),
    ApplyPlaybackParams,
    ApplyAudio,
    RefreshPauseState,
    ReloadConfig,
    Shutdown,
}

struct CpuSampler {
    last_ticks: u64,
    last_time: Instant,
    cached_pct: f32,
}

impl CpuSampler {
    fn new() -> Self {
        Self {
            last_ticks: read_proc_cpu_ticks().unwrap_or(0),
            last_time: Instant::now(),
            cached_pct: 0.0,
        }
    }

    fn sample_percent(&mut self) -> f32 {
        let elapsed = self.last_time.elapsed().as_secs_f32();
        if elapsed < 0.4 {
            return self.cached_pct;
        }
        if let Some(ticks) = read_proc_cpu_ticks() {
            let delta_ticks = ticks.saturating_sub(self.last_ticks) as f32;
            // Linux USER_HZ is 100 ticks/second
            let cpu_secs = delta_ticks / 100.0;
            self.cached_pct = ((cpu_secs / elapsed) * 100.0).clamp(0.0, 400.0);
            self.cached_pct = (self.cached_pct * 10.0).round() / 10.0;
            self.last_ticks = ticks;
            self.last_time = Instant::now();
        }
        self.cached_pct
    }
}

fn read_proc_cpu_ticks() -> Option<u64> {
    let raw = std::fs::read_to_string("/proc/self/stat").ok()?;
    let after_comm = raw.rsplit_once(')')?.1;
    let fields: Vec<&str> = after_comm.split_whitespace().collect();
    // utime is field index 11, stime is field index 12 after ')'
    let utime: u64 = fields.get(11)?.parse().ok()?;
    let stime: u64 = fields.get(12)?.parse().ok()?;
    Some(utime + stime)
}

struct SharedState {
    config: Config,
    backend_name: String,
    monitors: Vec<String>,
    playlist: PlaylistController,
    signals: Arc<RwLock<PauseSignals>>,
    cpu_sampler: Mutex<CpuSampler>,
}

struct MonitorSurface {
    name: String,
    window: Arc<Window>,
    renderer: LumeRenderer,
}

struct LumeApp {
    backend: Box<dyn DisplayBackend>,
    shared: Arc<RwLock<SharedState>>,
    surfaces: HashMap<WindowId, MonitorSurface>,
    last_frame: Instant,
    paused: bool,
}

impl LumeApp {
    fn sync_pause_and_audio(&mut self) {
        let (paused, effective_muted, volume) = {
            let guard = self.shared.read().unwrap_or_else(|e| e.into_inner());
            let signals = guard.signals.read().unwrap_or_else(|e| e.into_inner());
            let paused = signals
                .effective_pause_reason(&guard.config.smart_pause)
                .is_some();
            let auto_muted =
                guard.config.audio.auto_mute_on_other_audio && signals.other_audio_playing;
            let effective_muted = guard.config.audio.muted || auto_muted || paused;
            (paused, effective_muted, guard.config.audio.volume)
        };

        if self.paused != paused {
            self.paused = paused;
            info!(
                "LumeRust playback state: {}",
                if paused { "paused" } else { "playing" }
            );
        }

        for surf in self.surfaces.values_mut() {
            surf.renderer.set_paused(paused);
            surf.renderer.set_audio(effective_muted, volume);
        }
    }
}

impl ApplicationHandler<DaemonEvent> for LumeApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !self.surfaces.is_empty() {
            return;
        }

        let monitors: Vec<_> = event_loop.available_monitors().collect();
        let (cfg_snapshot, monitor_names) = {
            let mut guard = self.shared.write().unwrap_or_else(|e| e.into_inner());
            let names: Vec<String> = if monitors.is_empty() {
                vec!["default".to_string()]
            } else {
                monitors
                    .iter()
                    .enumerate()
                    .map(|(idx, m)| m.name().unwrap_or_else(|| format!("monitor-{idx}")))
                    .collect()
            };
            guard.monitors = names.clone();
            (guard.config.clone(), names)
        };

        let target_count = monitor_names.len().max(1);
        for idx in 0..target_count {
            let mon_name = monitor_names
                .get(idx)
                .cloned()
                .unwrap_or_else(|| format!("monitor-{idx}"));

            let mut attrs = self.backend.configure_window(Window::default_attributes());
            if let Some(mon) = monitors.get(idx) {
                if self.backend.kind() == BackendKind::GnomeWayland {
                    attrs = attrs.with_inner_size(mon.size());
                } else {
                    attrs = attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(
                        Some(mon.clone()),
                    )));
                }
            }

            match event_loop.create_window(attrs) {
                Ok(win) => {
                    let window = Arc::new(win);
                    let wid = window.id();
                    let source = cfg_snapshot.wallpaper_for_monitor(&mon_name);
                    match LumeRenderer::new(
                        Arc::clone(&window),
                        source,
                        &cfg_snapshot.performance,
                        &cfg_snapshot.grading,
                        &cfg_snapshot.audio,
                    ) {
                        Ok(renderer) => {
                            info!(
                                "Initialized wallpaper surface on monitor '{mon_name}' ({})",
                                source.label()
                            );
                            window.request_redraw();
                            self.surfaces.insert(
                                wid,
                                MonitorSurface {
                                    name: mon_name,
                                    window,
                                    renderer,
                                },
                            );
                        }
                        Err(err) => {
                            error!("Failed to initialize wgpu renderer for '{mon_name}': {err:#}");
                        }
                    }
                }
                Err(err) => {
                    error!("Failed to create surface window for '{mon_name}': {err:#}");
                }
            }
        }

        self.last_frame = Instant::now() - Duration::from_secs(1);
        self.sync_pause_and_audio();
        for surf in self.surfaces.values() {
            surf.window.request_redraw();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: DaemonEvent) {
        match event {
            DaemonEvent::ApplyWallpaper { source, monitor } => {
                let (perf, audio) = {
                    let guard = self.shared.read().unwrap_or_else(|e| e.into_inner());
                    (guard.config.performance.clone(), guard.config.audio.clone())
                };
                self.last_frame = Instant::now() - Duration::from_secs(1);
                for surf in self.surfaces.values_mut() {
                    if monitor.as_deref().is_none_or(|m| m == surf.name) {
                        if let Err(err) = surf.renderer.set_source(&source, &perf, &audio) {
                            warn!("Failed to switch wallpaper on '{}': {err:#}", surf.name);
                        } else {
                            surf.window.request_redraw();
                        }
                    }
                }
            }
            DaemonEvent::ApplyScale(scale) => {
                for surf in self.surfaces.values_mut() {
                    surf.renderer.set_scale_mode(scale);
                    surf.window.request_redraw();
                }
            }
            DaemonEvent::ApplyGrading(grading) => {
                for surf in self.surfaces.values_mut() {
                    surf.renderer.set_grading(grading);
                    surf.window.request_redraw();
                }
            }
            DaemonEvent::ApplyPlaybackParams => {
                let perf = self
                    .shared
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .config
                    .performance
                    .clone();
                self.last_frame = Instant::now() - Duration::from_secs(1);
                for surf in self.surfaces.values_mut() {
                    surf.renderer.set_playback_params(&perf);
                    surf.window.request_redraw();
                }
            }
            DaemonEvent::ApplyAudio | DaemonEvent::RefreshPauseState => {
                self.sync_pause_and_audio();
                if !self.paused {
                    self.last_frame = Instant::now() - Duration::from_secs(1);
                    for surf in self.surfaces.values() {
                        surf.window.request_redraw();
                    }
                }
            }
            DaemonEvent::ReloadConfig => {
                let cfg = self
                    .shared
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .config
                    .clone();
                self.last_frame = Instant::now() - Duration::from_secs(1);
                for surf in self.surfaces.values_mut() {
                    surf.renderer.set_grading(cfg.grading);
                    surf.renderer.set_playback_params(&cfg.performance);
                    surf.window.request_redraw();
                }
                self.sync_pause_and_audio();
            }
            DaemonEvent::Shutdown => {
                info!("Shutdown signal received, exiting lumerustd.");
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(surf) = self.surfaces.get_mut(&window_id) {
                    surf.renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::RedrawRequested => {
                if self.paused {
                    return;
                }
                if let Some(surf) = self.surfaces.get_mut(&window_id)
                    && let Err(err) = surf.renderer.render()
                {
                    warn!("Render error on '{}': {err:#}", surf.name);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Static Image Zero-FPS Mode + Smart Pause -> zero wakeups, ~0% CPU & GPU!
        let all_static_idle =
            !self.surfaces.is_empty() && self.surfaces.values().all(|s| s.renderer.is_static_idle());
        if self.paused || all_static_idle {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        let fps = {
            let guard = self.shared.read().unwrap_or_else(|e| e.into_inner());
            guard.config.performance.fps_cap.max(5)
        };
        let frame_interval = Duration::from_secs_f64(1.0 / f64::from(fps));
        let now = Instant::now();
        let next_tick = self.last_frame + frame_interval;

        if now >= next_tick {
            self.last_frame = now;
            for surf in self.surfaces.values() {
                surf.window.request_redraw();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(now + frame_interval));
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(next_tick));
        }
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    if daemon_already_running() {
        info!("lumerustd is already running on {}, exiting duplicate instance.", socket_path().display());
        return Ok(());
    }

    let config = Config::load_default().unwrap_or_else(|err| {
        warn!("Failed to load config ({err:#}), using defaults");
        Config::default()
    });

    let backend = detect_backend(&config.backend);
    info!("Starting lumerustd with backend: {}", backend.name());
    info!("Hint: {}", backend.setup_hint());

    // Persistent system tray owned by the daemon (stays alive when lumerust-ui is closed!)
    tray::spawn_daemon_tray();

    let signals = Arc::new(RwLock::new(PauseSignals::default()));
    let playlist = PlaylistController::from_config(&config.playlist);
    let shared = Arc::new(RwLock::new(SharedState {
        config,
        backend_name: backend.kind().to_string(),
        monitors: vec!["default".to_string()],
        playlist,
        signals: Arc::clone(&signals),
        cpu_sampler: Mutex::new(CpuSampler::new()),
    }));

    let event_loop = EventLoop::<DaemonEvent>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();

    let bg_shared = Arc::clone(&shared);
    let bg_proxy = proxy.clone();
    std::thread::Builder::new()
        .name("lumerust-runtime".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");

            rt.block_on(async move {
                let ipc_shared = Arc::clone(&bg_shared);
                let ipc_proxy = bg_proxy.clone();
                let ipc_task = tokio::spawn(run_ipc_server(ipc_shared, ipc_proxy));

                let pause_signals = Arc::clone(&signals);
                let pause_proxy = bg_proxy.clone();
                let temp_shared = Arc::clone(&bg_shared);
                let pause_task = tokio::spawn(run_smart_pause_watcher(
                    pause_signals,
                    Arc::new(move || {
                        temp_shared
                            .read()
                            .unwrap_or_else(|e| e.into_inner())
                            .config
                            .smart_pause
                            .max_cpu_temp_c
                    }),
                    Arc::new(move || {
                        let _ = pause_proxy.send_event(DaemonEvent::RefreshPauseState);
                    }),
                ));

                let pl_shared = Arc::clone(&bg_shared);
                let pl_proxy = bg_proxy.clone();
                let playlist_task = tokio::spawn(run_playlist_loop(pl_shared, pl_proxy));

                let _ = tokio::join!(ipc_task, pause_task, playlist_task);
            });
        })?;

    let mut app = LumeApp {
        backend,
        shared,
        surfaces: HashMap::new(),
        last_frame: Instant::now(),
        paused: false,
    };

    event_loop.run_app(&mut app)?;

    let sock = socket_path();
    let _ = std::fs::remove_file(sock);
    Ok(())
}

fn daemon_already_running() -> bool {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;

    let path = socket_path();
    let Ok(mut stream) = UnixStream::connect(&path) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
    let Ok(payload) = serde_json::to_string(&IpcRequest::Status) else {
        return false;
    };
    if stream.write_all(payload.as_bytes()).is_err() || stream.write_all(b"\n").is_err() {
        return false;
    }
    let mut line = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut line).is_ok() && !line.trim().is_empty()
}

async fn run_playlist_loop(shared: Arc<RwLock<SharedState>>, proxy: EventLoopProxy<DaemonEvent>) {
    let mut ticker = tokio::time::interval(Duration::from_secs(10));
    loop {
        ticker.tick().await;
        let next = {
            let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
            guard.playlist.tick()
        };
        if let Some(source) = next {
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                guard.config.default_wallpaper = source.clone();
                let _ = guard.config.save_default();
            }
            info!("Playlist auto-switched wallpaper to {}", source.label());
            let _ = proxy.send_event(DaemonEvent::ApplyWallpaper {
                source,
                monitor: None,
            });
        }
    }
}

async fn run_ipc_server(shared: Arc<RwLock<SharedState>>, proxy: EventLoopProxy<DaemonEvent>) {
    let path = socket_path();
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    let listener = match UnixListener::bind(&path) {
        Ok(l) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
            }
            info!("IPC server listening at {}", path.display());
            l
        }
        Err(err) => {
            error!("Failed to bind IPC socket {}: {err:#}", path.display());
            return;
        }
    };

    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let shared = Arc::clone(&shared);
        let proxy = proxy.clone();
        tokio::spawn(async move {
            let (read_half, mut write_half) = stream.into_split();
            let mut reader = BufReader::new(read_half);
            let mut line = String::new();
            if reader.read_line(&mut line).await.is_err() {
                return;
            }
            let response = match serde_json::from_str::<IpcRequest>(line.trim()) {
                Ok(req) => handle_ipc_request(req, &shared, &proxy),
                Err(err) => IpcResponse::Error {
                    message: format!("Malformed IPC request: {err}"),
                },
            };
            if let Ok(mut out) = serde_json::to_string(&response) {
                out.push('\n');
                let _ = write_half.write_all(out.as_bytes()).await;
            }
        });
    }
}

fn current_process_pss_mb() -> f32 {
    if let Ok(smaps) = std::fs::read_to_string("/proc/self/smaps_rollup") {
        for line in smaps.lines() {
            if let Some(rest) = line.strip_prefix("Pss:")
                && let Some(kb_str) = rest.split_whitespace().next()
                && let Ok(kb) = kb_str.parse::<f32>()
            {
                return (kb / 1024.0 * 10.0).round() / 10.0;
            }
        }
    }
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0.0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:")
            && let Some(kb_str) = rest.split_whitespace().next()
            && let Ok(kb) = kb_str.parse::<f32>()
        {
            return (kb / 1024.0 * 10.0).round() / 10.0;
        }
    }
    0.0
}

fn handle_ipc_request(
    request: IpcRequest,
    shared: &Arc<RwLock<SharedState>>,
    proxy: &EventLoopProxy<DaemonEvent>,
) -> IpcResponse {
    match request {
        IpcRequest::Ping => IpcResponse::Ok {
            message: "pong".to_string(),
        },
        IpcRequest::Status => {
            let guard = shared.read().unwrap_or_else(|e| e.into_inner());
            let signals = guard.signals.read().unwrap_or_else(|e| e.into_inner());
            let pause_reason = signals
                .effective_pause_reason(&guard.config.smart_pause)
                .map(|s| s.to_string());
            let cpu_percent = guard
                .cpu_sampler
                .lock()
                .map(|mut s| s.sample_percent())
                .unwrap_or(0.0);
            let cpu_temp_c = signals.cpu_temp_c.or_else(smart_pause::read_cpu_temp_c);
            IpcResponse::Status {
                data: DaemonStatus {
                    running: true,
                    backend: guard.backend_name.clone(),
                    paused: pause_reason.is_some(),
                    pause_reason,
                    active_wallpaper: guard.config.default_wallpaper.clone(),
                    monitors: guard.monitors.clone(),
                    fps_cap: guard.config.performance.fps_cap,
                    muted: guard.config.audio.muted,
                    volume: guard.config.audio.volume,
                    playlist_enabled: guard.playlist.is_enabled(),
                    playlist_len: guard.playlist.len(),
                    memory_mb: current_process_pss_mb(),
                    cpu_percent,
                    cpu_temp_c,
                    render_scale: guard.config.performance.render_scale,
                    playback_speed: guard.config.performance.playback_speed,
                },
            }
        }
        IpcRequest::GetConfig => {
            let guard = shared.read().unwrap_or_else(|e| e.into_inner());
            IpcResponse::Config {
                config: guard.config.clone(),
            }
        }
        IpcRequest::SetWallpaper { source, monitor } => {
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                if let Some(ref mon) = monitor {
                    guard.config.monitors.insert(mon.clone(), source.clone());
                } else {
                    guard.config.default_wallpaper = source.clone();
                }
                let _ = guard.config.save_default();
            }
            let label = source.label();
            let _ = proxy.send_event(DaemonEvent::ApplyWallpaper { source, monitor });
            IpcResponse::Ok {
                message: format!("Wallpaper set to {label}"),
            }
        }
        IpcRequest::SetShader { shader, monitor } => {
            let source = WallpaperSource::BuiltinShader { shader };
            handle_ipc_request(IpcRequest::SetWallpaper { source, monitor }, shared, proxy)
        }
        IpcRequest::Pause => {
            let guard = shared.read().unwrap_or_else(|e| e.into_inner());
            let mut sig = guard.signals.write().unwrap_or_else(|e| e.into_inner());
            sig.manual = true;
            sig.override_auto = false;
            drop(sig);
            let _ = proxy.send_event(DaemonEvent::RefreshPauseState);
            IpcResponse::Ok {
                message: "Paused".to_string(),
            }
        }
        IpcRequest::Resume => {
            let guard = shared.read().unwrap_or_else(|e| e.into_inner());
            let mut sig = guard.signals.write().unwrap_or_else(|e| e.into_inner());
            sig.manual = false;
            sig.override_auto = true;
            drop(sig);
            let _ = proxy.send_event(DaemonEvent::RefreshPauseState);
            IpcResponse::Ok {
                message: "Resumed".to_string(),
            }
        }
        IpcRequest::TogglePause => {
            let guard = shared.read().unwrap_or_else(|e| e.into_inner());
            let currently_paused = {
                let sig = guard.signals.read().unwrap_or_else(|e| e.into_inner());
                sig.effective_pause_reason(&guard.config.smart_pause).is_some()
            };
            let mut sig = guard.signals.write().unwrap_or_else(|e| e.into_inner());
            if currently_paused {
                sig.manual = false;
                sig.override_auto = true;
            } else {
                sig.manual = true;
                sig.override_auto = false;
            }
            let paused = !currently_paused;
            drop(sig);
            let _ = proxy.send_event(DaemonEvent::RefreshPauseState);
            IpcResponse::Ok {
                message: if paused { "Paused" } else { "Resumed" }.to_string(),
            }
        }
        IpcRequest::SetVolume { volume, muted } => {
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                guard.config.audio.volume = volume.clamp(0.0, 1.0);
                if let Some(m) = muted {
                    guard.config.audio.muted = m;
                }
                let _ = guard.config.save_default();
            }
            let _ = proxy.send_event(DaemonEvent::ApplyAudio);
            IpcResponse::Ok {
                message: "Audio updated".to_string(),
            }
        }
        IpcRequest::SetFps { fps } => {
            let clamped = fps.clamp(5, 144);
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                guard.config.performance.fps_cap = clamped;
                let _ = guard.config.save_default();
            }
            let _ = proxy.send_event(DaemonEvent::ApplyPlaybackParams);
            IpcResponse::Ok {
                message: format!("FPS cap set to {clamped}"),
            }
        }
        IpcRequest::SetScale { scale } => {
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                guard.config.performance.scale_mode = scale;
                let _ = guard.config.save_default();
            }
            let _ = proxy.send_event(DaemonEvent::ApplyScale(scale));
            IpcResponse::Ok {
                message: format!("Scale mode set to {}", scale.label()),
            }
        }
        IpcRequest::ApplyPreset { preset } => {
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                guard.config.performance.apply_preset(preset);
                let _ = guard.config.save_default();
            }
            let _ = proxy.send_event(DaemonEvent::ApplyPlaybackParams);
            IpcResponse::Ok {
                message: format!("Power preset: {} ({})", preset.label(), preset.detail()),
            }
        }
        IpcRequest::SetGrading { mut grading } => {
            grading.sanitize();
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                guard.config.grading = grading;
                let _ = guard.config.save_default();
            }
            let _ = proxy.send_event(DaemonEvent::ApplyGrading(grading));
            IpcResponse::Ok {
                message: "Visual grading updated".to_string(),
            }
        }
        IpcRequest::SetPlaybackSpeed { speed } => {
            let clamped = speed.clamp(0.25, 2.0);
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                guard.config.performance.playback_speed = clamped;
                let _ = guard.config.save_default();
            }
            let _ = proxy.send_event(DaemonEvent::ApplyPlaybackParams);
            IpcResponse::Ok {
                message: format!("Playback speed set to {clamped:.2}x"),
            }
        }
        IpcRequest::PlaylistNext => {
            let next = shared
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .playlist
                .next();
            match next {
                Some(source) => handle_ipc_request(
                    IpcRequest::SetWallpaper {
                        source,
                        monitor: None,
                    },
                    shared,
                    proxy,
                ),
                None => IpcResponse::Error {
                    message: "Playlist is empty".to_string(),
                },
            }
        }
        IpcRequest::PlaylistPrev => {
            let prev = shared
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .playlist
                .prev();
            match prev {
                Some(source) => handle_ipc_request(
                    IpcRequest::SetWallpaper {
                        source,
                        monitor: None,
                    },
                    shared,
                    proxy,
                ),
                None => IpcResponse::Error {
                    message: "Playlist is empty".to_string(),
                },
            }
        }
        IpcRequest::PlaylistSetEnabled { enabled } => {
            let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
            guard.config.playlist.enabled = enabled;
            let cfg_pl = guard.config.playlist.clone();
            guard.playlist.update_config(&cfg_pl);
            let _ = guard.config.save_default();
            IpcResponse::Ok {
                message: if enabled {
                    "Playlist enabled"
                } else {
                    "Playlist disabled"
                }
                .to_string(),
            }
        }
        IpcRequest::PlaylistAdd { source } => {
            let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
            let label = source.label();
            guard.config.playlist.items.push(source);
            let cfg_pl = guard.config.playlist.clone();
            guard.playlist.update_config(&cfg_pl);
            let _ = guard.config.save_default();
            IpcResponse::Ok {
                message: format!("Added {label} to playlist"),
            }
        }
        IpcRequest::PlaylistClear => {
            let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
            guard.config.playlist.items.clear();
            let cfg_pl = guard.config.playlist.clone();
            guard.playlist.update_config(&cfg_pl);
            let _ = guard.config.save_default();
            IpcResponse::Ok {
                message: "Playlist cleared".to_string(),
            }
        }
        IpcRequest::UpdateConfig { mut config } => {
            config.sanitize();
            {
                let mut guard = shared.write().unwrap_or_else(|e| e.into_inner());
                let cfg_pl = config.playlist.clone();
                guard.playlist.update_config(&cfg_pl);
                guard.config = config;
                let _ = guard.config.save_default();
            }
            let _ = proxy.send_event(DaemonEvent::ReloadConfig);
            IpcResponse::Ok {
                message: "Configuration updated".to_string(),
            }
        }
        IpcRequest::Shutdown => {
            tray::restore_gnome_wallpaper_backup();
            let _ = proxy.send_event(DaemonEvent::Shutdown);
            IpcResponse::Ok {
                message: "Shutting down lumerustd".to_string(),
            }
        }
    }
}
