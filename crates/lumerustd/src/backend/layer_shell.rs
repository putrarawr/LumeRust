use super::{BackendKind, DisplayBackend};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::window::{Fullscreen, WindowAttributes};

/// Wayland `wlr-layer-shell` backend for Hyprland, Sway, Niri, River, and KDE Plasma 6.
pub struct WlrLayerShellBackend;

impl DisplayBackend for WlrLayerShellBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::WlrLayerShell
    }

    fn name(&self) -> &'static str {
        "Wayland (wlr-layer-shell)"
    }

    fn configure_window(&self, attrs: WindowAttributes) -> WindowAttributes {
        attrs
            .with_title("LumeRust Layer Surface")
            .with_decorations(false)
            .with_resizable(false)
            .with_fullscreen(Some(Fullscreen::Borderless(None)))
            .with_name("lumerust-layer", "lumerust-layer")
    }

    fn setup_hint(&self) -> &'static str {
        "For Hyprland/Sway, add a windowrule for `lumerust-layer` or run with native layer-shell compositor support."
    }
}
