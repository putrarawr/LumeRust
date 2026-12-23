use iced::widget::{button, container, scrollable, slider, text_input, toggler};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

pub const RADIUS: f32 = 12.0;
pub const RADIUS_SM: f32 = 8.0;

// Strict Dark Monochrome Palette (Obsidian / Graphite / Silver / Pure White)
pub const BG_CANVAS: Color = Color::from_rgb(0.043, 0.043, 0.051); // #0B0B0D
pub const BG_SIDEBAR: Color = Color::from_rgb(0.063, 0.063, 0.075); // #101013
pub const BG_CARD: Color = Color::from_rgb(0.086, 0.086, 0.102); // #16161A
pub const BG_ELEVATED: Color = Color::from_rgb(0.118, 0.118, 0.137); // #1E1E23
pub const BG_HOVER: Color = Color::from_rgb(0.153, 0.153, 0.176); // #27272D

pub const BORDER_SUBTLE: Color = Color::from_rgb(0.149, 0.149, 0.173); // #26262C
pub const BORDER_STRONG: Color = Color::from_rgb(0.243, 0.243, 0.278); // #3E3E47

pub const TEXT_PRIMARY: Color = Color::from_rgb(0.957, 0.957, 0.965); // #F4F4F6
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.580, 0.580, 0.627); // #9494A0
pub const TEXT_MUTED: Color = Color::from_rgb(0.392, 0.392, 0.435); // #64646F

pub const ACCENT_WHITE: Color = Color::from_rgb(0.957, 0.957, 0.965); // #F4F4F6
pub const ACCENT_DARK_TEXT: Color = Color::from_rgb(0.043, 0.043, 0.051); // #0B0B0D

pub fn monochrome_theme() -> Theme {
    Theme::custom(
        "LumeRust Monochrome".to_string(),
        iced::theme::Palette {
            background: BG_CANVAS,
            text: TEXT_PRIMARY,
            primary: ACCENT_WHITE,
            success: Color::from_rgb(0.85, 0.85, 0.88),
            danger: Color::from_rgb(0.75, 0.75, 0.78),
        },
    )
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: RADIUS.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    }
}

pub fn card_active_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_ELEVATED)),
        border: Border {
            color: ACCENT_WHITE,
            width: 1.25,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn pill_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_ELEVATED)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: RADIUS_SM.into(),
        },
        ..Default::default()
    }
}

pub fn toast_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_ELEVATED)),
        border: Border {
            color: BORDER_STRONG,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn preview_swatch_style(tone: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(Color::from_rgb(tone, tone, tone + 0.012))),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: RADIUS_SM.into(),
        },
        ..Default::default()
    }
}

pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::WHITE,
        button::Status::Pressed => Color::from_rgb(0.82, 0.82, 0.85),
        button::Status::Disabled => BG_ELEVATED,
        button::Status::Active => ACCENT_WHITE,
    };
    let text_color = match status {
        button::Status::Disabled => TEXT_MUTED,
        _ => ACCENT_DARK_TEXT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_col) = match status {
        button::Status::Hovered => (BG_HOVER, BORDER_STRONG),
        button::Status::Pressed => (BG_CARD, BORDER_SUBTLE),
        button::Status::Disabled => (BG_CARD, BORDER_SUBTLE),
        button::Status::Active => (BG_ELEVATED, BORDER_SUBTLE),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: if matches!(status, button::Status::Disabled) {
            TEXT_MUTED
        } else {
            TEXT_PRIMARY
        },
        border: Border {
            color: border_col,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            BG_ELEVATED
        } else {
            match status {
                button::Status::Hovered => BG_CARD,
                _ => Color::TRANSPARENT,
            }
        };
        let border_col = if active {
            BORDER_STRONG
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
            border: Border {
                color: border_col,
                width: 1.0,
                radius: RADIUS.into(),
            },
            ..Default::default()
        }
    }
}

pub fn chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        if active {
            primary_button(theme, status)
        } else {
            secondary_button(theme, status)
        }
    }
}

pub fn mono_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_col = match status {
        text_input::Status::Focused => ACCENT_WHITE,
        text_input::Status::Hovered => BORDER_STRONG,
        _ => BORDER_SUBTLE,
    };
    text_input::Style {
        background: Background::Color(BG_SIDEBAR),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: RADIUS.into(),
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color::from_rgba(1.0, 1.0, 1.0, 0.2),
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
                Background::Color(BORDER_SUBTLE),
            ),
            width: 4.0,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 7.0 },
            background: Background::Color(handle_bg),
            border_width: 1.0,
            border_color: BG_CANVAS,
        },
    }
}

pub fn mono_toggler(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let (bg, fg, border_col) = match status {
        toggler::Status::Active { is_toggled: true }
        | toggler::Status::Hovered { is_toggled: true } => {
            (ACCENT_WHITE, ACCENT_DARK_TEXT, ACCENT_WHITE)
        }
        toggler::Status::Hovered { is_toggled: false } => (BG_HOVER, TEXT_PRIMARY, BORDER_STRONG),
        _ => (BG_ELEVATED, TEXT_SECONDARY, BORDER_SUBTLE),
    };
    toggler::Style {
        background: bg,
        background_border_width: 1.0,
        background_border_color: border_col,
        foreground: fg,
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
    }
}

pub fn mono_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    style.vertical_rail.background = Some(Background::Color(Color::TRANSPARENT));
    style.vertical_rail.scroller.color = BORDER_STRONG;
    style.vertical_rail.scroller.border = Border {
        radius: 6.0.into(),
        ..Default::default()
    };
    style
}
