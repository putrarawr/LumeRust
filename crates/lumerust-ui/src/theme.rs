use iced::widget::{button, container, scrollable, slider, text_input, toggler};
use iced::{Background, Border, Color, Theme};

// Strict nested radius system (outer bento 12px, nested frames/controls 8px, micro pills 6px)
pub const RADIUS: f32 = 12.0;
pub const RADIUS_INNER: f32 = 8.0;
pub const RADIUS_SM: f32 = 6.0;

// Dark Monochrome Bento Admin Palette (Obsidian / Graphite / Slate / Chalk White)
pub const BG_CANVAS: Color = Color::from_rgb(0.031, 0.031, 0.039); // #08080A
pub const BG_SIDEBAR: Color = Color::from_rgb(0.047, 0.047, 0.059); // #0C0C0F
pub const BG_CARD: Color = Color::from_rgb(0.067, 0.067, 0.082); // #111115
pub const BG_ELEVATED: Color = Color::from_rgb(0.098, 0.098, 0.122); // #19191F
pub const BG_HOVER: Color = Color::from_rgb(0.133, 0.133, 0.165); // #22222A
pub const BG_ACTIVE_SEG: Color = Color::from_rgb(0.141, 0.141, 0.176); // #24242D
pub const BG_BAR_TRACK: Color = Color::from_rgb(0.106, 0.106, 0.133); // #1B1B22

pub const BORDER_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.065);
pub const BORDER_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.15);
pub const BORDER_ACTIVE: Color = Color::from_rgb(0.957, 0.957, 0.965); // #F4F4F6

pub const TEXT_PRIMARY: Color = Color::from_rgb(0.949, 0.949, 0.961); // #F2F2F5
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.569, 0.569, 0.620); // #91919E
pub const TEXT_MUTED: Color = Color::from_rgb(0.357, 0.357, 0.408); // #5B5B68

pub const ACCENT_WHITE: Color = Color::from_rgb(0.949, 0.949, 0.961); // #F2F2F5
pub const ACCENT_DARK_TEXT: Color = Color::from_rgb(0.031, 0.031, 0.039); // #08080A

pub const STATUS_LIVE: Color = Color::from_rgb(0.92, 0.92, 0.95);
pub const STATUS_OFF: Color = Color::from_rgb(0.357, 0.357, 0.408);

pub fn monochrome_theme() -> Theme {
    Theme::custom(
        "LumeRust Monochrome Dashboard".to_string(),
        iced::theme::Palette {
            background: BG_CANVAS,
            text: TEXT_PRIMARY,
            primary: ACCENT_WHITE,
            success: Color::from_rgb(0.84, 0.84, 0.88),
            danger: Color::from_rgb(0.72, 0.72, 0.76),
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
        ..Default::default()
    }
}

pub fn stat_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn dropzone_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        border: Border {
            color: BORDER_HOVER,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn notice_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_ELEVATED)),
        border: Border {
            color: BORDER_HOVER,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn thumb_frame_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: RADIUS_INNER.into(),
        },
        ..Default::default()
    }
}

pub fn badge_style(_theme: &Theme) -> container::Style {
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

pub fn segment_shell_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn bar_track_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_BAR_TRACK)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

pub fn bar_fill_style(shade: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(Color::from_rgb(shade, shade, shade + 0.015))),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

/// Primary CTA — strictly reserved for ONE primary action per view.
pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::WHITE,
        button::Status::Pressed => Color::from_rgb(0.84, 0.84, 0.87),
        button::Status::Disabled => BG_ELEVATED,
        button::Status::Active => ACCENT_WHITE,
    };
    let text_color = if matches!(status, button::Status::Disabled) {
        TEXT_MUTED
    } else {
        ACCENT_DARK_TEXT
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
        button::Status::Hovered => (BG_HOVER, BORDER_HOVER),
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

pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_col, text_col) = match status {
        button::Status::Hovered => (BG_ELEVATED, BORDER_HOVER, TEXT_PRIMARY),
        button::Status::Pressed => (BG_CARD, BORDER_SUBTLE, TEXT_PRIMARY),
        button::Status::Disabled => (Color::TRANSPARENT, Color::TRANSPARENT, TEXT_MUTED),
        button::Status::Active => (Color::TRANSPARENT, BORDER_SUBTLE, TEXT_SECONDARY),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text_col,
        border: Border {
            color: border_col,
            width: 1.0,
            radius: RADIUS.into(),
        },
        ..Default::default()
    }
}

pub fn icon_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_col, text_col) = match status {
        button::Status::Hovered => (BG_HOVER, BORDER_HOVER, TEXT_PRIMARY),
        button::Status::Pressed => (BG_CARD, BORDER_SUBTLE, TEXT_PRIMARY),
        _ => (BG_ELEVATED, BORDER_SUBTLE, TEXT_SECONDARY),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text_col,
        border: Border {
            color: border_col,
            width: 1.0,
            radius: RADIUS_INNER.into(),
        },
        ..Default::default()
    }
}

pub fn tile_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border_col, border_w) = if active {
            let bg = if matches!(status, button::Status::Hovered) {
                BG_HOVER
            } else {
                BG_ELEVATED
            };
            (bg, BORDER_ACTIVE, 1.5)
        } else {
            match status {
                button::Status::Hovered => (BG_ELEVATED, BORDER_HOVER, 1.0),
                button::Status::Pressed => (BG_CARD, BORDER_SUBTLE, 1.0),
                _ => (BG_CARD, BORDER_SUBTLE, 1.0),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: border_col,
                width: border_w,
                radius: RADIUS.into(),
            },
            ..Default::default()
        }
    }
}

pub fn segment_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border_col, text_col) = if active {
            (BG_ACTIVE_SEG, BORDER_HOVER, TEXT_PRIMARY)
        } else {
            match status {
                button::Status::Hovered => (BG_ELEVATED, Color::TRANSPARENT, TEXT_PRIMARY),
                _ => (Color::TRANSPARENT, Color::TRANSPARENT, TEXT_SECONDARY),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text_col,
            border: Border {
                color: border_col,
                width: 1.0,
                radius: RADIUS_INNER.into(),
            },
            ..Default::default()
        }
    }
}

pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border_col, text_col) = if active {
            (BG_ELEVATED, BORDER_SUBTLE, TEXT_PRIMARY)
        } else {
            match status {
                button::Status::Hovered => (BG_CARD, Color::TRANSPARENT, TEXT_PRIMARY),
                _ => (Color::TRANSPARENT, Color::TRANSPARENT, TEXT_SECONDARY),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text_col,
            border: Border {
                color: border_col,
                width: 1.0,
                radius: RADIUS_INNER.into(),
            },
            ..Default::default()
        }
    }
}

pub fn mono_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_col = match status {
        text_input::Status::Focused => BORDER_ACTIVE,
        text_input::Status::Hovered => BORDER_HOVER,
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
                Background::Color(BORDER_HOVER),
            ),
            width: 3.0,
            border: Border {
                radius: 3.0.into(),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 6.5 },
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
        toggler::Status::Hovered { is_toggled: false } => (BG_HOVER, TEXT_PRIMARY, BORDER_HOVER),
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
    style.vertical_rail.scroller.color = Color::from_rgba(1.0, 1.0, 1.0, 0.14);
    style.vertical_rail.scroller.border = Border {
        radius: 6.0.into(),
        ..Default::default()
    };
    style
}
