use super::{BackendKind, DisplayBackend};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::window::{Fullscreen, WindowAttributes};

/// GNOME Wayland backend.
///
/// Mutter does not implement `wlr-layer-shell`, so LumeRust spawns a borderless
/// Wayland surface tagged with `app_id = "lumerust-surface"`. The thin companion
/// GNOME Shell extension (`lumerust-bridge@putrarawr.github.io`) detects this
/// surface, pins it onto `global.background_group`, hides it from Alt+Tab/Overview,
/// and reports fullscreen/maximized state over D-Bus.
pub struct GnomeWaylandBackend;

impl DisplayBackend for GnomeWaylandBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::GnomeWayland
    }

    fn name(&self) -> &'static str {
        "GNOME Wayland (lumerust-bridge)"
    }

    fn configure_window(&self, attrs: WindowAttributes) -> WindowAttributes {
        attrs
            .with_title("LumeRust Wallpaper Surface")
            .with_decorations(false)
            .with_resizable(false)
            .with_fullscreen(Some(Fullscreen::Borderless(None)))
            .with_name("lumerust-surface", "lumerust-surface")
    }

    fn setup_hint(&self) -> &'static str {
        "Enable the GNOME Shell bridge extension (`gnome-extensions enable lumerust-bridge@putrarawr.github.io`) to pin the surface behind desktop icons."
    }
}
