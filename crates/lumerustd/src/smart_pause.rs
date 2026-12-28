use lumerust_core::SmartPauseConfig;
use std::process::Command;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tracing::{debug, info};
use zbus::{Connection, Proxy, interface};

#[derive(Debug, Default, Clone)]
pub struct PauseSignals {
    pub manual: bool,
    pub override_auto: bool,
    pub fullscreen: bool,
    pub maximized: bool,
    pub on_battery: bool,
    pub power_saver: bool,
    pub screen_locked: bool,
    pub high_temp: bool,
    pub cpu_temp_c: Option<f32>,
    pub other_audio_playing: bool,
}

impl PauseSignals {
    pub fn effective_pause_reason(&self, cfg: &SmartPauseConfig) -> Option<&'static str> {
        if self.manual {
            return Some("manual");
        }
        if cfg.pause_on_screen_lock && self.screen_locked {
            return Some("screen locked");
        }
        if self.override_auto {
            return None;
        }
        if cfg.pause_on_fullscreen && self.fullscreen {
            return Some("fullscreen app");
        }
        if cfg.pause_on_maximized && self.maximized {
            return Some("maximized window");
        }
        if cfg.pause_on_high_temp && self.high_temp {
            return Some("high CPU temp");
        }
        if cfg.pause_on_power_saver && self.power_saver {
            return Some("power-saver mode");
        }
        if cfg.pause_on_battery && self.on_battery {
            return Some("on battery");
        }
        None
    }
}

struct GnomeBridgeDbus {
    signals: Arc<RwLock<PauseSignals>>,
    on_change: Arc<dyn Fn() + Send + Sync>,
}

#[interface(name = "io.github.putrarawr.LumeRust")]
impl GnomeBridgeDbus {
    fn set_fullscreen_state(&self, active: bool) {
        if let Ok(mut guard) = self.signals.write()
            && guard.fullscreen != active
        {
            guard.fullscreen = active;
            drop(guard);
            (self.on_change)();
        }
    }

    fn set_maximized_state(&self, active: bool) {
        if let Ok(mut guard) = self.signals.write()
            && guard.maximized != active
        {
            guard.maximized = active;
            drop(guard);
            (self.on_change)();
        }
    }
}

pub async fn run_smart_pause_watcher(
    signals: Arc<RwLock<PauseSignals>>,
    max_temp_provider: Arc<dyn Fn() -> f32 + Send + Sync>,
    on_change: Arc<dyn Fn() + Send + Sync>,
) {
    if let Ok(session_conn) = Connection::session().await {
        let iface = GnomeBridgeDbus {
            signals: Arc::clone(&signals),
            on_change: Arc::clone(&on_change),
        };
        if session_conn
            .object_server()
            .at("/io/github/putrarawr/LumeRust", iface)
            .await
            .is_ok()
            && session_conn
                .request_name("io.github.putrarawr.LumeRust")
                .await
                .is_ok()
        {
            info!("Registered D-Bus bridge: io.github.putrarawr.LumeRust");
        }
        let _keep_alive = session_conn;
        poll_system_signals(signals, max_temp_provider, on_change).await;
    } else {
        poll_system_signals(signals, max_temp_provider, on_change).await;
    }
}

async fn poll_system_signals(
    signals: Arc<RwLock<PauseSignals>>,
    max_temp_provider: Arc<dyn Fn() -> f32 + Send + Sync>,
    on_change: Arc<dyn Fn() + Send + Sync>,
) {
    let sys_conn = Connection::system().await.ok();
    let sess_conn = Connection::session().await.ok();

    let mut ticker = tokio::time::interval(Duration::from_secs(3));
    loop {
        ticker.tick().await;

        let mut on_battery = false;
        let mut power_saver = false;
        let mut screen_locked = false;

        if let Some(ref conn) = sys_conn {
            if let Ok(proxy) = Proxy::new(
                conn,
                "org.freedesktop.UPower",
                "/org/freedesktop/UPower",
                "org.freedesktop.UPower",
            )
            .await
                && let Ok(val) = proxy.get_property::<bool>("OnBattery").await
            {
                on_battery = val;
            }

            if let Ok(proxy) = Proxy::new(
                conn,
                "org.freedesktop.UPower.PowerProfiles",
                "/org/freedesktop/UPower/PowerProfiles",
                "org.freedesktop.UPower.PowerProfiles",
            )
            .await
                && let Ok(profile) = proxy.get_property::<String>("ActiveProfile").await
            {
                power_saver = profile == "power-saver";
            }
        }

        if let Some(ref conn) = sess_conn
            && let Ok(proxy) = Proxy::new(
                conn,
                "org.gnome.ScreenSaver",
                "/org/gnome/ScreenSaver",
                "org.gnome.ScreenSaver",
            )
            .await
            && let Ok(active) = proxy.call::<_, _, bool>("GetActive", &()).await
        {
            screen_locked = active;
        }

        let cpu_temp = read_cpu_temp_c();
        let max_temp = (max_temp_provider)();
        let other_audio = detect_other_audio_streams();

        let mut changed = false;
        if let Ok(mut guard) = signals.write() {
            // 5°C hysteresis so thermal auto-pause doesn't rapidly toggle on/off
            let next_high_temp = match cpu_temp {
                Some(t) if guard.high_temp => t >= (max_temp - 5.0),
                Some(t) => t >= max_temp,
                None => false,
            };

            guard.cpu_temp_c = cpu_temp;
            if guard.on_battery != on_battery
                || guard.power_saver != power_saver
                || guard.screen_locked != screen_locked
                || guard.high_temp != next_high_temp
                || guard.other_audio_playing != other_audio
            {
                guard.on_battery = on_battery;
                guard.power_saver = power_saver;
                guard.screen_locked = screen_locked;
                guard.high_temp = next_high_temp;
                guard.other_audio_playing = other_audio;
                changed = true;
            }
        }

        if changed {
            debug!(
                "Smart-pause signals updated: battery={on_battery}, power_saver={power_saver}, locked={screen_locked}, temp={cpu_temp:?}, other_audio={other_audio}"
            );
            (on_change)();
        }
    }
}

/// Reads CPU package temperature in Celsius from Linux thermal / hwmon sysfs.
pub fn read_cpu_temp_c() -> Option<f32> {
    let mut best: Option<f32> = None;

    if let Ok(entries) = std::fs::read_dir("/sys/class/thermal") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let zone_type = std::fs::read_to_string(dir.join("type"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            let is_cpu = zone_type.contains("x86_pkg_temp")
                || zone_type.contains("cpu")
                || zone_type.contains("core")
                || zone_type.contains("tctl")
                || zone_type.contains("acpitz");
            if !is_cpu {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(dir.join("temp"))
                && let Ok(milli) = raw.trim().parse::<f32>()
            {
                let c = if milli > 200.0 { milli / 1000.0 } else { milli };
                if (10.0..=125.0).contains(&c) {
                    if zone_type.contains("x86_pkg_temp") || zone_type.contains("tctl") {
                        return Some((c * 10.0).round() / 10.0);
                    }
                    best = Some(best.map_or(c, |prev| prev.max(c)));
                }
            }
        }
    }

    best.map(|c| (c * 10.0).round() / 10.0)
}

fn detect_other_audio_streams() -> bool {
    let Ok(output) = Command::new("pactl")
        .args(["list", "sink-inputs"])
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for block in text.split("Sink Input #").skip(1) {
        let lower = block.to_ascii_lowercase();
        if lower.contains("corked: yes") {
            continue;
        }
        if lower.contains("gst-launch-1.0") || lower.contains("lumerustd") {
            continue;
        }
        return true;
    }
    false
}
