use ksni::TrayMethods;
use lumerust_core::{IpcClient, IpcRequest};

struct LumeTray;

impl ksni::Tray for LumeTray {
    fn id(&self) -> String {
        "io.github.putrarawr.LumeRust".to_string()
    }

    fn title(&self) -> String {
        "LumeRust".to_string()
    }

    fn icon_name(&self) -> String {
        "preferences-desktop-wallpaper".to_string()
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            StandardItem {
                label: "Pause / Resume Wallpaper".into(),
                activate: Box::new(|_| {
                    send_ipc_bg(IpcRequest::TogglePause);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Next Playlist Wallpaper".into(),
                activate: Box::new(|_| {
                    send_ipc_bg(IpcRequest::PlaylistNext);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Stop LumeRust Daemon".into(),
                activate: Box::new(|_| {
                    send_ipc_bg(IpcRequest::Shutdown);
                }),
                ..Default::default()
            }
            .into(),
        ]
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

pub fn spawn_tray() {
    std::thread::spawn(|| {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            rt.block_on(async {
                if let Ok(_handle) = LumeTray.spawn().await {
                    std::future::pending::<()>().await;
                }
            });
        }
    });
}
