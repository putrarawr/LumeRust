use iced::widget::{button, container, scrollable, slider, text_input, toggler};
use iced::{Background, Border, Color, Theme};

// Consistent radius tokens (outer workspace 16px, cards 12px, pills/inputs 10px, inner media 8px)
pub const RADIUS_WORKSPACE: f32 = 16.0;
pub const RADIUS: f32 = 12.0;
pub const RADIUS_CONTROL: f32 = 10.0;
pub const RADIUS_INNER: f32 = 8.0;
pub const RADIUS_PILL: f32 = 999.0;

// Frosted Liquid Glass Monochrome Palette (translucent layers over WGSL refraction backdrop)
pub const BG_SHELL: Color = Color::TRANSPARENT;
pub const BG_WORKSPACE: Color = Color::from_rgba(0.047, 0.047, 0.063, 0.44);
pub const BG_GLASS_CHROME: Color = Color::from_rgba(0.043, 0.043, 0.059, 0.62);
pub const BG_CARD: Color = Color::from_rgba(0.075, 0.075, 0.098, 0.78);
pub const BG_CARD_HOVER: Color = Color::from_rgba(0.110, 0.110, 0.141, 0.84);
pub const BG_PILL: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.075);
pub const BG_PILL_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.145);
pub const BG_INPUT: Color = Color::from_rgba(0.075, 0.075, 0.098, 0.82);

pub const RIM_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.075);
pub const RIM_GLASS: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.13);
pub const RIM_ACTIVE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.88);

pub const TEXT_PRIMARY: Color = Color::from_rgb(0.961, 0.961, 0.973); // #F5F5F8
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.620, 0.620, 0.671); // #9E9EAB
pub const TEXT_MUTED: Color = Color::from_rgb(0.412, 0.412, 0.467); // #696977

pub const ACCENT_WHITE: Color = Color::from_rgb(0.973, 0.973, 0.984); // #F8F8FB
pub const ACCENT_DARK: Color = Color::from_rgb(0.039, 0.039, 0.047); // #0A0A0C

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

pub fn shell_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SHELL)),
        border: glass_border(RADIUS_WORKSPACE, RIM_GLASS),
        ..Default::default()
    }
}

pub fn glass_chrome_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_GLASS_CHROME)),
        border: glass_border(RADIUS, RIM_GLASS),
        ..Default::default()
    }
}

pub fn workspace_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_WORKSPACE)),
        border: glass_border(RADIUS_WORKSPACE, RIM_SUBTLE),
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        border: glass_border(RADIUS, RIM_SUBTLE),
        ..Default::default()
    }
}

pub fn spotlight_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.063, 0.063, 0.082, 0.72))),
        border: glass_border(RADIUS, RIM_GLASS),
        ..Default::default()
    }
}

pub fn dropzone_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.070, 0.070, 0.090, 0.65))),
        border: glass_border(RADIUS, RIM_GLASS),
        ..Default::default()
    }
}

pub fn notice_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.110, 0.110, 0.141, 0.90))),
        border: glass_border(RADIUS, RIM_GLASS),
        ..Default::default()
    }
}

pub fn thumb_frame_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.043, 0.043, 0.055, 0.85))),
        border: glass_border(RADIUS_INNER, RIM_SUBTLE),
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
        ..Default::default()
    }
}

/// Translucent frosted glass pill button.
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

/// Frosted inline tab pill.
pub fn tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, text_col, rim) = if active {
            (BG_PILL_HOVER, TEXT_PRIMARY, RIM_GLASS)
        } else {
            match status {
                button::Status::Hovered => (BG_PILL, TEXT_PRIMARY, Color::TRANSPARENT),
                _ => (Color::TRANSPARENT, TEXT_MUTED, Color::TRANSPARENT),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text_col,
            border: glass_border(RADIUS_INNER, rim),
            ..Default::default()
        }
    }
}

/// Frosted sidebar navigation item.
pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, text_col, rim) = if active {
            (BG_PILL_HOVER, TEXT_PRIMARY, RIM_GLASS)
        } else {
            match status {
                button::Status::Hovered => (BG_PILL, TEXT_PRIMARY, RIM_SUBTLE),
                _ => (Color::TRANSPARENT, TEXT_SECONDARY, Color::TRANSPARENT),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text_col,
            border: glass_border(RADIUS_CONTROL, rim),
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

/// Clickable wallpaper tile with frosted rim; crisp white selection ring when active.
pub fn tile_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Hovered => BG_CARD_HOVER,
            button::Status::Pressed => BG_WORKSPACE,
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
            ..Default::default()
        }
    }
}

/// Soft borderless search input.
pub fn mono_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let bg = match status {
        text_input::Status::Focused => BG_CARD_HOVER,
        text_input::Status::Hovered => Color::from_rgb(0.102, 0.102, 0.120),
        _ => BG_INPUT,
    };
    text_input::Style {
        background: Background::Color(bg),
        border: no_border(RADIUS_CONTROL),
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
    }
}

pub fn mono_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let handle_bg = match status {
        slider::Status::Hovered | slider::Status::Dragged => Color::WHITE,
        slider::Status::Active => ACCENT_WHITE,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(ACCENT_WHITE),
                Background::Color(BG_PILL),
            ),
            width: 4.0,
            border: no_border(4.0),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 6.5 },
            background: Background::Color(handle_bg),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}

pub fn mono_toggler(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let (bg, fg) = match status {
        toggler::Status::Active { is_toggled: true }
        | toggler::Status::Hovered { is_toggled: true } => (ACCENT_WHITE, ACCENT_DARK),
        toggler::Status::Hovered { is_toggled: false } => (BG_PILL_HOVER, TEXT_PRIMARY),
        _ => (BG_PILL, TEXT_SECONDARY),
    };
    toggler::Style {
        background: bg,
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: fg,
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
    }
}

pub fn mono_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    style.vertical_rail.background = Some(Background::Color(Color::TRANSPARENT));
    style.vertical_rail.scroller.color = Color::from_rgba(1.0, 1.0, 1.0, 0.12);
    style.vertical_rail.scroller.border = no_border(6.0);
    style
}
