use iced::widget::{button, container, scrollable, slider, text_input, toggler};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

// Consistent radius tokens (outer workspace 16px, cards 14px, pills/inputs 10px, inner media 8px)
pub const RADIUS_WORKSPACE: f32 = 16.0;
pub const RADIUS: f32 = 14.0;
pub const RADIUS_CONTROL: f32 = 10.0;
pub const RADIUS_INNER: f32 = 8.0;
pub const RADIUS_PILL: f32 = 999.0;

// Frosted Obsidian Liquid Glass Palette (pure monochrome, specular rims + real Shadow elevation)
pub const BG_SHELL: Color = Color::TRANSPARENT;
pub const BG_CARD: Color = Color::from_rgba(0.067, 0.067, 0.086, 0.68);
pub const BG_CARD_HOVER: Color = Color::from_rgba(0.105, 0.105, 0.133, 0.78);
pub const BG_PILL: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.085);
pub const BG_PILL_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.165);
pub const BG_INPUT: Color = Color::from_rgba(0.055, 0.055, 0.072, 0.76);

pub const RIM_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.10);
pub const RIM_GLASS: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.17);
pub const RIM_ACTIVE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.90);

pub const TEXT_PRIMARY: Color = Color::from_rgb(0.961, 0.961, 0.973); // #F5F5F8
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.650, 0.650, 0.700); // #A6A6B3
pub const TEXT_MUTED: Color = Color::from_rgb(0.435, 0.435, 0.490); // #6F6F7D

pub const ACCENT_WHITE: Color = Color::from_rgb(0.973, 0.973, 0.984); // #F8F8FB
pub const ACCENT_DARK: Color = Color::from_rgb(0.035, 0.035, 0.047); // #09090C

pub fn monochrome_theme() -> Theme {
    Theme::custom(
        "LumeRust Frosted Liquid Glass".to_string(),
        iced::theme::Palette {
            background: Color::TRANSPARENT,
            text: TEXT_PRIMARY,
            primary: ACCENT_WHITE,
            success: Color::from_rgb(0.88, 0.88, 0.92),
            danger: Color::from_rgb(0.78, 0.78, 0.82),
        },
    )
}

fn no_border(radius: f32) -> Border {
    Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: radius.into(),
    }
}

fn glass_border(radius: f32, color: Color) -> Border {
    Border {
        color,
        width: 1.0,
        radius: radius.into(),
    }
}

fn glass_shadow(blur: f32, alpha: f32) -> Shadow {
    Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, alpha),
        offset: Vector::new(0.0, 8.0),
        blur_radius: blur,
    }
}

pub fn shell_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SHELL)),
        border: glass_border(RADIUS_WORKSPACE, RIM_GLASS),
        ..Default::default()
    }
}

/// Top floating glass header & dock bar (Reference 1 & 2 aesthetic).
pub fn glass_chrome_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.055, 0.055, 0.074, 0.62))),
        border: glass_border(RADIUS, RIM_GLASS),
        shadow: glass_shadow(22.0, 0.42),
        ..Default::default()
    }
}

/// Floating pill dock container for the main navigation tabs (Reference 2 `UI Tabs`).
pub fn dock_tray_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.035, 0.035, 0.047, 0.82))),
        border: glass_border(RADIUS_PILL, Color::from_rgba(1.0, 1.0, 1.0, 0.12)),
        shadow: glass_shadow(18.0, 0.45),
        ..Default::default()
    }
}

pub fn dock_dot_style(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(if active {
            Color::WHITE
        } else {
            Color::TRANSPARENT
        })),
        border: no_border(RADIUS_PILL),
        shadow: if active {
            Shadow {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.55),
                offset: Vector::ZERO,
                blur_radius: 6.0,
            }
        } else {
            Shadow::default()
        },
        ..Default::default()
    }
}

pub fn workspace_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border: no_border(RADIUS_WORKSPACE),
        ..Default::default()
    }
}

/// Translucent Frosted Liquid Glass card with specular rim & soft elevation shadow.
pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        border: glass_border(RADIUS, RIM_SUBTLE),
        shadow: glass_shadow(20.0, 0.36),
        ..Default::default()
    }
}

pub fn segmented_tray_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.031, 0.031, 0.043, 0.86))),
        border: glass_border(RADIUS_CONTROL, Color::from_rgba(1.0, 1.0, 1.0, 0.08)),
        ..Default::default()
    }
}

pub fn value_pill_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.035, 0.035, 0.047, 0.90))),
        border: glass_border(8.0, Color::from_rgba(1.0, 1.0, 1.0, 0.08)),
        ..Default::default()
    }
}

pub fn dropzone_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.055, 0.055, 0.075, 0.62))),
        border: glass_border(RADIUS, RIM_GLASS),
        ..Default::default()
    }
}

pub fn notice_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.090, 0.090, 0.118, 0.86))),
        border: glass_border(RADIUS, RIM_GLASS),
        shadow: glass_shadow(16.0, 0.35),
        ..Default::default()
    }
}

pub fn thumb_frame_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.035, 0.035, 0.047, 0.90))),
        border: glass_border(RADIUS_INNER, Color::from_rgba(1.0, 1.0, 1.0, 0.07)),
        ..Default::default()
    }
}

pub fn white_pill_badge(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(ACCENT_WHITE)),
        border: no_border(RADIUS_PILL),
        ..Default::default()
    }
}

pub fn subtle_pill_badge(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_PILL)),
        border: glass_border(RADIUS_PILL, RIM_SUBTLE),
        ..Default::default()
    }
}

/// Crisp white primary CTA (used sparingly for the main focal action).
pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::WHITE,
        button::Status::Pressed => Color::from_rgb(0.84, 0.84, 0.88),
        button::Status::Disabled => BG_PILL,
        button::Status::Active => ACCENT_WHITE,
    };
    let text_color = if matches!(status, button::Status::Disabled) {
        TEXT_MUTED
    } else {
        ACCENT_DARK
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: no_border(RADIUS_CONTROL),
        shadow: glass_shadow(12.0, 0.25),
        ..Default::default()
    }
}

/// Frosted liquid glass pill button with specular rim highlight.
pub fn tonal_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, rim) = match status {
        button::Status::Hovered => (BG_PILL_HOVER, RIM_GLASS),
        button::Status::Pressed => (BG_CARD, RIM_SUBTLE),
        button::Status::Disabled => (Color::from_rgba(1.0, 1.0, 1.0, 0.03), Color::TRANSPARENT),
        button::Status::Active => (BG_PILL, RIM_SUBTLE),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: if matches!(status, button::Status::Disabled) {
            TEXT_MUTED
        } else {
            TEXT_PRIMARY
        },
        border: glass_border(RADIUS_CONTROL, rim),
        ..Default::default()
    }
}

/// Completely quiet glass text button.
pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_col) = match status {
        button::Status::Hovered => (BG_PILL, TEXT_PRIMARY),
        button::Status::Pressed => (BG_CARD, TEXT_PRIMARY),
        button::Status::Disabled => (Color::TRANSPARENT, TEXT_MUTED),
        button::Status::Active => (Color::TRANSPARENT, TEXT_SECONDARY),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text_col,
        border: no_border(RADIUS_CONTROL),
        ..Default::default()
    }
}

/// Reference-2 (`UI Tabs` v.1 / v.3) Floating Dock Tab Pill: raised smoked-glass capsule when active.
pub fn dock_tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, text_col, rim, shadow) = if active {
            (
                Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                TEXT_PRIMARY,
                Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                glass_shadow(10.0, 0.32),
            )
        } else {
            match status {
                button::Status::Hovered => (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.065),
                    TEXT_PRIMARY,
                    Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                    Shadow::default(),
                ),
                _ => (
                    Color::TRANSPARENT,
                    TEXT_SECONDARY,
                    Color::TRANSPARENT,
                    Shadow::default(),
                ),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text_col,
            border: glass_border(RADIUS_PILL, rim),
            shadow,
            ..Default::default()
        }
    }
}

/// Luxury segmented pill segment: crisp pure-white elevated pill when active.
pub fn tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, text_col) = if active {
            let white = match status {
                button::Status::Hovered => Color::WHITE,
                _ => ACCENT_WHITE,
            };
            (white, ACCENT_DARK)
        } else {
            match status {
                button::Status::Hovered => (Color::from_rgba(1.0, 1.0, 1.0, 0.08), TEXT_PRIMARY),
                _ => (Color::TRANSPARENT, TEXT_MUTED),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text_col,
            border: no_border(RADIUS_INNER),
            ..Default::default()
        }
    }
}

/// Compact square glass icon button (`+`, `×`).
pub fn icon_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_col, rim) = match status {
        button::Status::Hovered => (BG_PILL_HOVER, TEXT_PRIMARY, RIM_GLASS),
        button::Status::Pressed => (BG_CARD, TEXT_PRIMARY, RIM_SUBTLE),
        _ => (BG_PILL, TEXT_SECONDARY, RIM_SUBTLE),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text_col,
        border: glass_border(RADIUS_INNER, rim),
        ..Default::default()
    }
}

/// Clickable frosted wallpaper tile with specular rim; crisp white selection ring when active.
pub fn tile_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Hovered => BG_CARD_HOVER,
            button::Status::Pressed => Color::from_rgba(0.035, 0.035, 0.047, 0.90),
            _ => {
                if active {
                    BG_CARD_HOVER
                } else {
                    BG_CARD
                }
            }
        };
        let border = if active {
            Border {
                color: RIM_ACTIVE,
                width: 1.5,
                radius: RADIUS.into(),
            }
        } else {
            glass_border(RADIUS, RIM_SUBTLE)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: TEXT_PRIMARY,
            border,
            shadow: glass_shadow(14.0, 0.28),
            ..Default::default()
        }
    }
}

/// Soft frosted glass search input.
pub fn mono_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let (bg, rim) = match status {
        text_input::Status::Focused => (BG_CARD_HOVER, RIM_GLASS),
        text_input::Status::Hovered => (Color::from_rgba(0.095, 0.095, 0.122, 0.85), RIM_SUBTLE),
        _ => (BG_INPUT, RIM_SUBTLE),
    };
    text_input::Style {
        background: Background::Color(bg),
        border: glass_border(RADIUS_PILL, rim),
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
    }
}

/// Precision hardware studio fader slider: 6px rounded rail + collared white dial knob.
pub fn mono_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let (handle_bg, collar) = match status {
        slider::Status::Hovered | slider::Status::Dragged => {
            (Color::WHITE, Color::from_rgb(0.025, 0.025, 0.035))
        }
        slider::Status::Active => (ACCENT_WHITE, Color::from_rgb(0.039, 0.039, 0.055)),
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(ACCENT_WHITE),
                Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.13)),
            ),
            width: 6.0,
            border: no_border(6.0),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 8.5 },
            background: Background::Color(handle_bg),
            border_width: 2.5,
            border_color: collar,
        },
    }
}

pub fn mono_toggler(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let (bg, fg, border_w, border_c) = match status {
        toggler::Status::Active { is_toggled: true }
        | toggler::Status::Hovered { is_toggled: true } => {
            (ACCENT_WHITE, ACCENT_DARK, 0.0, Color::TRANSPARENT)
        }
        toggler::Status::Hovered { is_toggled: false } => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.15),
            TEXT_PRIMARY,
            1.0,
            RIM_GLASS,
        ),
        _ => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            TEXT_SECONDARY,
            1.0,
            RIM_SUBTLE,
        ),
    };
    toggler::Style {
        background: bg,
        background_border_width: border_w,
        background_border_color: border_c,
        foreground: fg,
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
    }
}

pub fn mono_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    style.vertical_rail.background = Some(Background::Color(Color::TRANSPARENT));
    style.vertical_rail.scroller.color = Color::from_rgba(1.0, 1.0, 1.0, 0.16);
    style.vertical_rail.scroller.border = no_border(6.0);
    style
}
