use iced::widget::{button, container, scrollable, slider, text_input, toggler};
use iced::{Background, Border, Color, Theme};

// Consistent radius tokens (outer workspace 16px, cards 12px, pills/inputs 10px, inner media 8px)
pub const RADIUS_WORKSPACE: f32 = 16.0;
pub const RADIUS: f32 = 12.0;
pub const RADIUS_CONTROL: f32 = 10.0;
pub const RADIUS_INNER: f32 = 8.0;
pub const RADIUS_PILL: f32 = 999.0;

// Borderless Dark Monochrome Tonal Ramp (depth via surface luminance, zero wireframe clutter)
pub const BG_SHELL: Color = Color::from_rgb(0.039, 0.039, 0.047); // #0A0A0C outer frame + sidebar
pub const BG_WORKSPACE: Color = Color::from_rgb(0.063, 0.063, 0.075); // #101013 rounded inner canvas
pub const BG_CARD: Color = Color::from_rgb(0.090, 0.090, 0.106); // #17171B borderless bento card
pub const BG_CARD_HOVER: Color = Color::from_rgb(0.114, 0.114, 0.133); // #1D1D22 hover lift
pub const BG_PILL: Color = Color::from_rgb(0.137, 0.137, 0.161); // #232329 soft tonal button
pub const BG_PILL_HOVER: Color = Color::from_rgb(0.173, 0.173, 0.204); // #2C2C34 pill hover
pub const BG_INPUT: Color = Color::from_rgb(0.090, 0.090, 0.106); // #17171B borderless input
pub const BG_BAR_BASE: Color = Color::from_rgb(0.145, 0.145, 0.173); // #25252C chart base

pub const TEXT_PRIMARY: Color = Color::from_rgb(0.957, 0.957, 0.969); // #F4F4F7
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.588, 0.588, 0.635); // #9696A2
pub const TEXT_MUTED: Color = Color::from_rgb(0.376, 0.376, 0.424); // #60606C

pub const ACCENT_WHITE: Color = Color::from_rgb(0.973, 0.973, 0.980); // #F8F8FA
pub const ACCENT_DARK: Color = Color::from_rgb(0.039, 0.039, 0.047); // #0A0A0C

pub fn monochrome_theme() -> Theme {
    Theme::custom(
        "LumeRust Tonal Monochrome".to_string(),
        iced::theme::Palette {
            background: BG_SHELL,
            text: TEXT_PRIMARY,
            primary: ACCENT_WHITE,
            success: Color::from_rgb(0.86, 0.86, 0.90),
            danger: Color::from_rgb(0.76, 0.76, 0.80),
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

pub fn shell_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SHELL)),
        border: no_border(0.0),
        ..Default::default()
    }
}

pub fn workspace_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_WORKSPACE)),
        border: no_border(RADIUS_WORKSPACE),
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        border: no_border(RADIUS),
        ..Default::default()
    }
}

pub fn spotlight_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb(0.075, 0.075, 0.090))),
        border: no_border(RADIUS),
        ..Default::default()
    }
}

pub fn dropzone_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb(0.078, 0.078, 0.094))),
        border: no_border(RADIUS),
        ..Default::default()
    }
}

pub fn notice_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD_HOVER)),
        border: no_border(RADIUS),
        ..Default::default()
    }
}

pub fn thumb_frame_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_WORKSPACE)),
        border: no_border(RADIUS_INNER),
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
        border: no_border(RADIUS_PILL),
        ..Default::default()
    }
}

pub fn bar_fill_style(shade: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(Color::from_rgb(shade, shade, shade + 0.014))),
        border: no_border(5.0),
        ..Default::default()
    }
}

pub fn bar_track_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_BAR_BASE)),
        border: no_border(5.0),
        ..Default::default()
    }
}

/// Crisp white borderless primary CTA (used sparingly for the main action).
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

/// Soft borderless tonal pill button (like Withdraw / Trade / Transfer in reference).
pub fn tonal_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => BG_PILL_HOVER,
        button::Status::Pressed => BG_CARD,
        button::Status::Disabled => BG_CARD,
        button::Status::Active => BG_PILL,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: if matches!(status, button::Status::Disabled) {
            TEXT_MUTED
        } else {
            TEXT_PRIMARY
        },
        border: no_border(RADIUS_CONTROL),
        ..Default::default()
    }
}

/// Completely borderless quiet text button.
pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_col) = match status {
        button::Status::Hovered => (BG_CARD_HOVER, TEXT_PRIMARY),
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

/// Borderless inline tab pill (soft fill when active, clean text when inactive).
pub fn tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, text_col) = if active {
            (BG_PILL, TEXT_PRIMARY)
        } else {
            match status {
                button::Status::Hovered => (BG_CARD_HOVER, TEXT_PRIMARY),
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

/// Borderless sidebar navigation item.
pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, text_col) = if active {
            (BG_CARD_HOVER, TEXT_PRIMARY)
        } else {
            match status {
                button::Status::Hovered => (BG_CARD, TEXT_PRIMARY),
                _ => (Color::TRANSPARENT, TEXT_SECONDARY),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text_col,
            border: no_border(RADIUS_CONTROL),
            ..Default::default()
        }
    }
}

/// Compact borderless square icon button (`+`, `×`).
pub fn icon_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_col) = match status {
        button::Status::Hovered => (BG_PILL_HOVER, TEXT_PRIMARY),
        button::Status::Pressed => (BG_WORKSPACE, TEXT_PRIMARY),
        _ => (BG_PILL, TEXT_SECONDARY),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text_col,
        border: no_border(RADIUS_INNER),
        ..Default::default()
    }
}

/// Clickable wallpaper tile: borderless by default, clean 1.5px white selection ring ONLY when active.
pub fn tile_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = match status {
            button::Status::Hovered => BG_CARD_HOVER,
            button::Status::Pressed => BG_WORKSPACE,
            _ => if active { BG_CARD_HOVER } else { Color::from_rgb(0.078, 0.078, 0.094) },
        };
        let border = if active {
            Border {
                color: ACCENT_WHITE,
                width: 1.5,
                radius: RADIUS.into(),
            }
        } else {
            no_border(RADIUS)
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
