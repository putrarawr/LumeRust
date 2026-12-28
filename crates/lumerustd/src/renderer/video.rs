use anyhow::{Context, Result};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use tracing::{info, warn};

pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Hardware-accelerated looping video decoder using GStreamer (VA-API/NVDEC auto)
/// with seamless FFmpeg fallback, adaptive render scaling, playback speed, and
/// true idle pause (releases frame buffer & terminates decoder while paused).
pub struct VideoPlayer {
    path: PathBuf,
    width: u32,
    height: u32,
    fps: u32,
    playback_speed: f32,
    hardware_decode: bool,
    muted: bool,
    volume: f32,
    running: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    active_child: Arc<Mutex<Option<Child>>>,
    latest_frame: Arc<Mutex<Option<VideoFrame>>>,
    worker: Option<JoinHandle<()>>,
}

impl VideoPlayer {
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        path: &Path,
        target_width: u32,
        target_height: u32,
        fps: u32,
        playback_speed: f32,
        hardware_decode: bool,
        muted: bool,
        volume: f32,
    ) -> Result<Self> {
        let (width, height) = probe_scaled_dimensions(path, target_width, target_height);
        let running = Arc::new(AtomicBool::new(true));
        let paused = Arc::new(AtomicBool::new(false));
        let active_child = Arc::new(Mutex::new(None));
        let latest_frame = Arc::new(Mutex::new(None));

        let mut player = Self {
            path: path.to_path_buf(),
            width,
            height,
            fps: fps.clamp(5, 60),
            playback_speed: playback_speed.clamp(0.25, 2.0),
            hardware_decode,
            muted,
            volume: volume.clamp(0.0, 1.0),
            running,
            paused,
            active_child,
            latest_frame,
            worker: None,
        };
        player.spawn_worker()?;
        Ok(player)
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
        if paused {
            if let Ok(mut guard) = self.active_child.lock()
                && let Some(child) = guard.as_mut()
            {
                let _ = child.kill();
            }
            if let Ok(mut slot) = self.latest_frame.lock() {
                // True idle pause: immediately free buffered 8MB frame from RAM
                *slot = None;
            }
        }
    }

    pub fn reconfigure_audio(&mut self, muted: bool, volume: f32) -> Result<()> {
        let vol = volume.clamp(0.0, 1.0);
        if self.muted == muted && (self.volume - vol).abs() < 0.01 {
            return Ok(());
        }
        self.muted = muted;
        self.volume = vol;
        self.restart()
    }

    pub fn reconfigure_playback(&mut self, width: u32, height: u32, fps: u32, speed: f32) -> Result<()> {
        let (w, h) = probe_scaled_dimensions(&self.path, width, height);
        let f = fps.clamp(5, 60);
        let s = speed.clamp(0.25, 2.0);
        if self.width == w && self.height == h && self.fps == f && (self.playback_speed - s).abs() < 0.01 {
            return Ok(());
        }
        self.width = w;
        self.height = h;
        self.fps = f;
        self.playback_speed = s;
        self.restart()
    }

    pub fn restart(&mut self) -> Result<()> {
        self.stop_worker();
        self.running = Arc::new(AtomicBool::new(true));
        self.spawn_worker()
    }

    pub fn take_latest_frame(&self) -> Option<VideoFrame> {
        self.latest_frame.lock().ok()?.take()
    }

    fn spawn_worker(&mut self) -> Result<()> {
        let path = self.path.clone();
        let width = self.width;
        let height = self.height;
        let fps = self.fps;
        let speed = self.playback_speed;
        let hardware_decode = self.hardware_decode;
        let muted = self.muted;
        let volume = self.volume;
        let running = Arc::clone(&self.running);
        let paused = Arc::clone(&self.paused);
        let active_child = Arc::clone(&self.active_child);
        let latest_frame = Arc::clone(&self.latest_frame);

        let use_gst = command_exists("gst-launch-1.0");
        let use_ffmpeg = command_exists("ffmpeg");
        if !use_gst && !use_ffmpeg {
            anyhow::bail!("Neither `gst-launch-1.0` nor `ffmpeg` is installed for video decoding.");
        }

        // Only attach GStreamer audio sink if the video actually contains an audio track.
        let attach_audio = !muted && volume > 0.01 && has_audio_stream(&path);
        // Use FFmpeg when custom playback speed != 1.0x (clean setpts support); otherwise prefer GStreamer VA-API
        let prefer_ffmpeg = (speed - 1.0).abs() >= 0.02 && use_ffmpeg;

        let handle = thread::Builder::new()
            .name("lumerust-video".into())
            .spawn(move || {
                let frame_bytes = (width as usize) * (height as usize) * 4;
                let mut buf = Vec::new();

                while running.load(Ordering::Relaxed) {
                    if paused.load(Ordering::Relaxed) {
                        // Drop scratch buffer during true idle pause to keep RAM minimal
                        if !buf.is_empty() {
                            buf = Vec::new();
                        }
                        thread::sleep(std::time::Duration::from_millis(120));
                        continue;
                    }

                    if buf.len() != frame_bytes {
                        buf.resize(frame_bytes, 0);
                    }

                    let child_res = if !prefer_ffmpeg && use_gst {
                        spawn_gstreamer(&path, width, height, fps, !attach_audio, volume)
                    } else {
                        spawn_ffmpeg(&path, width, height, fps, speed, hardware_decode)
                    };

                    let mut child = match child_res {
                        Ok(c) => c,
                        Err(err) => {
                            warn!("Video decoder spawn failed: {err:#}");
                            thread::sleep(std::time::Duration::from_secs(1));
                            continue;
                        }
                    };

                    let Some(mut stdout) = child.stdout.take() else {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    };

                    if let Ok(mut guard) = active_child.lock() {
                        *guard = Some(child);
                    }

                    while running.load(Ordering::Relaxed) {
                        if paused.load(Ordering::Relaxed) {
                            break;
                        }
                        if stdout.read_exact(&mut buf).is_err() {
                            break;
                        }
                        if let Ok(mut slot) = latest_frame.lock() {
                            match slot.as_mut() {
                                Some(existing) if existing.rgba.len() == buf.len() => {
                                    std::mem::swap(&mut existing.rgba, &mut buf);
                                }
                                _ => {
                                    *slot = Some(VideoFrame {
                                        width,
                                        height,
                                        rgba: std::mem::replace(&mut buf, vec![0u8; frame_bytes]),
                                    });
                                }
                            }
                        }
                    }

                    if let Ok(mut guard) = active_child.lock()
                        && let Some(mut c) = guard.take()
                    {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                }
            })
            .context("Failed to spawn video decoder thread")?;

        self.worker = Some(handle);
        Ok(())
    }

    fn stop_worker(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Ok(mut guard) = self.active_child.lock()
            && let Some(child) = guard.as_mut()
        {
            let _ = child.kill();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

fn probe_scaled_dimensions(path: &Path, max_w: u32, max_h: u32) -> (u32, u32) {
    let box_w = max_w.clamp(320, 3840);
    let box_h = max_h.clamp(180, 2160);

    if command_exists("ffprobe")
        && let Ok(out) = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=width,height",
                "-of",
                "csv=p=0:s=x",
            ])
            .arg(path)
            .output()
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        if let Some((w_str, h_str)) = txt.trim().split_once('x')
            && let (Ok(nat_w), Ok(nat_h)) = (w_str.parse::<u32>(), h_str.parse::<u32>())
            && nat_w > 0
            && nat_h > 0
        {
            let scale = (box_w as f32 / nat_w as f32)
                .min(box_h as f32 / nat_h as f32)
                .min(1.0);
            let w = ((nat_w as f32 * scale).round() as u32).clamp(64, 3840) & !1;
            let h = ((nat_h as f32 * scale).round() as u32).clamp(64, 2160) & !1;
            return (w.max(64), h.max(64));
        }
    }

    (box_w & !1, box_h & !1)
}

fn has_audio_stream(path: &Path) -> bool {
    if !command_exists("ffprobe") {
        return true;
    }
    Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=index",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .map(|out| out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty())
        .unwrap_or(true)
}

fn command_exists(name: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {name} >/dev/null 2>&1"))
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn spawn_gstreamer(
    path: &Path,
    width: u32,
    height: u32,
    fps: u32,
    muted: bool,
    volume: f32,
) -> Result<Child> {
    info!(
        "Starting GStreamer VA-API video pipeline for {} ({}x{} @ {}fps, muted={})",
        path.display(),
        width,
        height,
        fps,
        muted
    );

    let mut args = vec![
        "-q".to_string(),
        "filesrc".to_string(),
        format!("location={}", path.display()),
        "!".to_string(),
        "decodebin".to_string(),
        "name=dec".to_string(),
        "dec.".to_string(),
        "!".to_string(),
        "queue".to_string(),
        "!".to_string(),
        "videoconvert".to_string(),
        "!".to_string(),
        "videoscale".to_string(),
        "!".to_string(),
        "videorate".to_string(),
        "!".to_string(),
        format!("video/x-raw,format=RGBA,width={width},height={height},framerate={fps}/1"),
        "!".to_string(),
        "fdsink".to_string(),
        "fd=1".to_string(),
    ];

    if !muted && volume > 0.01 {
        args.extend([
            "dec.".to_string(),
            "!".to_string(),
            "queue".to_string(),
            "!".to_string(),
            "audioconvert".to_string(),
            "!".to_string(),
            "volume".to_string(),
            format!("volume={volume:.2}"),
            "!".to_string(),
            "autoaudiosink".to_string(),
        ]);
    }

    Command::new("gst-launch-1.0")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Failed to launch gst-launch-1.0")
}

fn spawn_ffmpeg(
    path: &Path,
    width: u32,
    height: u32,
    fps: u32,
    speed: f32,
    hardware_decode: bool,
) -> Result<Child> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-loglevel", "error", "-stream_loop", "-1"]);
    if hardware_decode {
        cmd.args(["-hwaccel", "auto"]);
    }
    let pts_factor = 1.0 / speed.clamp(0.25, 2.0);
    let vf = format!(
        "setpts={pts_factor:.3}*PTS,fps={fps},scale={width}:{height}:flags=fast_bilinear"
    );
    cmd.arg("-i")
        .arg(path)
        .args([
            "-an",
            "-vf",
            &vf,
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    cmd.spawn().context("Failed to launch ffmpeg")
}
