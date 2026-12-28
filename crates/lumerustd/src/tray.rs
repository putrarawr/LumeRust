use ksni::TrayMethods;
use lumerust_core::{IpcClient, IpcRequest, PowerPreset};
use std::process::Command;

struct DaemonTray;

impl ksni::Tray for DaemonTray {
    fn id(&self) -> String {
        "io.github.putrarawr.LumeRust".to_string()
    }

    fn title(&self) -> String {
        "LumeRust".to_string()
    }

    fn icon_name(&self) -> String {
        "lumerust".to_string()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        launch_studio_ui();
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            StandardItem {
                label: "Open LumeRust Studio".into(),
                activate: Box::new(|_| launch_studio_ui()),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Pause / Resume".into(),
                activate: Box::new(|_| send_ipc_bg(IpcRequest::TogglePause)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Next Playlist Wallpaper".into(),
                activate: Box::new(|_| send_ipc_bg(IpcRequest::PlaylistNext)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Eco (24 fps · 75%)".into(),
                activate: Box::new(|_| {
                    send_ipc_bg(IpcRequest::ApplyPreset {
                        preset: PowerPreset::Eco,
                    })
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Balanced (30 fps)".into(),
                activate: Box::new(|_| {
                    send_ipc_bg(IpcRequest::ApplyPreset {
                        preset: PowerPreset::Balanced,
                    })
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Smooth (60 fps)".into(),
                activate: Box::new(|_| {
                    send_ipc_bg(IpcRequest::ApplyPreset {
                        preset: PowerPreset::Smooth,
                    })
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Stop LumeRust".into(),
                activate: Box::new(|_| {
                    restore_gnome_wallpaper_backup();
                    send_ipc_bg(IpcRequest::Shutdown);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

fn launch_studio_ui() {
    let already_open = Command::new("pgrep")
        .args(["-x", "lumerust-ui"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if already_open {
        return;
    }

    let mut cmd = if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
        && dir.join("lumerust-ui").exists()
    {
        Command::new(dir.join("lumerust-ui"))
    } else {
        Command::new("lumerust-ui")
    };

    if let Ok(mut child) = cmd.spawn() {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

fn send_ipc_bg(req: IpcRequest) {
    std::thread::spawn(move || {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            let _ = rt.block_on(IpcClient::default().send(&req));
        }
    });
}

/// Restores the backed-up GNOME static wallpaper when stopped from the system tray.
pub fn restore_gnome_wallpaper_backup() {
    let Some(backup_path) = dirs::cache_dir().map(|c| c.join("lumerust").join("original-gnome-bg.json")) else {
        return;
    };
    let Ok(raw) = std::fs::read_to_string(&backup_path) else {
        return;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };

    if let Some(uri) = val.get("picture_uri").and_then(|v| v.as_str())
        && !uri.is_empty()
    {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", "picture-uri", uri])
            .status();
    }
    if let Some(uri) = val.get("picture_uri_dark").and_then(|v| v.as_str())
        && !uri.is_empty()
    {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", "picture-uri-dark", uri])
            .status();
    }
    if let Some(opts) = val.get("picture_options").and_then(|v| v.as_str())
        && !opts.is_empty()
    {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", "picture-options", opts])
            .status();
    }
    if let Some(ss) = val.get("screensaver_uri").and_then(|v| v.as_str())
        && !ss.is_empty()
    {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.screensaver", "picture-uri", ss])
            .status();
    }
}

pub fn spawn_daemon_tray() {
    std::thread::Builder::new()
        .name("lumerust-tray".into())
        .spawn(|| {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async {
                    if let Ok(_handle) = DaemonTray.spawn().await {
                        std::future::pending::<()>().await;
                    }
                });
            }
        })
        .ok();
}
