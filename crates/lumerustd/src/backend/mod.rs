pub mod gnome_wayland;
pub mod layer_shell;
pub mod x11;

use std::fmt;
use winit::window::WindowAttributes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    GnomeWayland,
    WlrLayerShell,
    X11,
}

impl fmt::Display for BackendKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GnomeWayland => write!(f, "gnome-wayland"),
            Self::WlrLayerShell => write!(f, "wlr-layer-shell"),
            Self::X11 => write!(f, "x11"),
        }
    }
}

pub trait DisplayBackend: Send + Sync {
    fn kind(&self) -> BackendKind;
    fn name(&self) -> &'static str;
    fn configure_window(&self, attrs: WindowAttributes) -> WindowAttributes;
    fn setup_hint(&self) -> &'static str;
}

pub fn detect_backend(override_name: &str) -> Box<dyn DisplayBackend> {
    let forced = override_name.trim().to_ascii_lowercase();
    match forced.as_str() {
        "gnome" | "gnome-wayland" => return Box::new(gnome_wayland::GnomeWaylandBackend),
        "wayland" | "layer-shell" | "wlr-layer-shell" => {
            return Box::new(layer_shell::WlrLayerShellBackend);
        }
        "x11" => return Box::new(x11::X11Backend),
        _ => {}
    }

    let session_type = std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let has_wayland = std::env::var("WAYLAND_DISPLAY").is_ok();

    if session_type == "wayland" || has_wayland {
        if desktop.contains("gnome") || desktop.contains("ubuntu") {
            Box::new(gnome_wayland::GnomeWaylandBackend)
        } else {
            Box::new(layer_shell::WlrLayerShellBackend)
        }
    } else {
        Box::new(x11::X11Backend)
    }
}
