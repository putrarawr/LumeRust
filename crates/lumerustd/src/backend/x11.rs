use super::{BackendKind, DisplayBackend};
use winit::platform::x11::{WindowAttributesExtX11, WindowType};
use winit::window::{Fullscreen, WindowAttributes};

/// X11 desktop window backend (`_NET_WM_WINDOW_TYPE_DESKTOP`) for XFCE, Cinnamon, i3, bspwm.
pub struct X11Backend;

impl DisplayBackend for X11Backend {
    fn kind(&self) -> BackendKind {
        BackendKind::X11
    }

    fn name(&self) -> &'static str {
        "X11 (_NET_WM_WINDOW_TYPE_DESKTOP)"
    }

    fn configure_window(&self, attrs: WindowAttributes) -> WindowAttributes {
        attrs
            .with_title("LumeRust Desktop Surface")
            .with_decorations(false)
            .with_resizable(false)
            .with_fullscreen(Some(Fullscreen::Borderless(None)))
            .with_x11_window_type(vec![WindowType::Desktop])
            .with_name("lumerust-surface", "LumeRust")
    }

    fn setup_hint(&self) -> &'static str {
        "Running natively on X11 with _NET_WM_WINDOW_TYPE_DESKTOP."
    }
}
