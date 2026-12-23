use super::{BackendKind, DisplayBackend};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::window::WindowAttributes;

/// GNOME Wayland backend.
///
/// Mutter does not implement `wlr-layer-shell`, so LumeRust spawns a borderless
/// Wayland surface tagged with title `io.github.putrarawr.LumeRustSurface` and
/// `app_id = "lumerust-surface"`. The companion GNOME Shell extension
/// (`lumerust-bridge@putrarawr.github.io`) hides this window from Overview,
/// Alt+Tab, and Dock, keeps it minimized/lowered, clones it into GNOME's
/// `BackgroundManager` via `Clutter.Clone`, and reports fullscreen/maximized
/// state over D-Bus.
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
            .with_title("io.github.putrarawr.LumeRustSurface")
            .with_decorations(false)
            .with_resizable(false)
            .with_name("lumerust-surface", "lumerust-surface")
    }

    fn setup_hint(&self) -> &'static str {
        "Enable the GNOME Shell bridge extension (`gnome-extensions enable lumerust-bridge@putrarawr.github.io`) and re-login once so it clones the surface behind desktop icons."
    }
}
