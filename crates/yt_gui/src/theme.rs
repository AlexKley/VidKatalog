use iced::border::Radius;
use iced::theme::Palette;
use iced::widget::{
    button, container, pick_list, progress_bar, rule, scrollable, text_editor, text_input,
};
use iced::{Border, Color, Shadow, Theme, Vector};

// Design tokens from docs/06_Design_System.md (Dark Mode Nativo)
pub const BG_PRIMARY: Color = Color::from_rgb(15.0 / 255.0, 17.0 / 255.0, 21.0 / 255.0); // #0F1115
pub const BG_SURFACE: Color = Color::from_rgb(24.0 / 255.0, 27.0 / 255.0, 32.0 / 255.0); // #181B20
pub const BG_HOVER: Color = Color::from_rgb(34.0 / 255.0, 38.0 / 255.0, 46.0 / 255.0); // #22262E
pub const BORDER_SUBTLE: Color = Color::from_rgb(45.0 / 255.0, 50.0 / 255.0, 59.0 / 255.0); // #2D323B
pub const TEXT_PRIMARY: Color = Color::from_rgb(243.0 / 255.0, 244.0 / 255.0, 246.0 / 255.0); // #F3F4F6
pub const TEXT_SECONDARY: Color = Color::from_rgb(156.0 / 255.0, 163.0 / 255.0, 175.0 / 255.0); // #9CA3AF
pub const ACCENT_RED: Color = Color::from_rgb(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0); // #EF4444
pub const ACCENT_RED_HOVER: Color = Color::from_rgb(220.0 / 255.0, 38.0 / 255.0, 38.0 / 255.0);
pub const ACCENT_RED_SOFT: Color =
    Color::from_rgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.16);
pub const FAVORITE_AMBER: Color = Color::from_rgb(245.0 / 255.0, 158.0 / 255.0, 11.0 / 255.0); // #F59E0B
pub const FAVORITE_AMBER_SOFT: Color =
    Color::from_rgba(245.0 / 255.0, 158.0 / 255.0, 11.0 / 255.0, 0.16);
pub const STATUS_OK: Color = Color::from_rgb(16.0 / 255.0, 185.0 / 255.0, 129.0 / 255.0);
pub const STATUS_OK_SOFT: Color =
    Color::from_rgba(16.0 / 255.0, 185.0 / 255.0, 129.0 / 255.0, 0.14);

// Spacing & geometry (multiples of 4px per docs/06_Design_System.md)
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const SIDEBAR_WIDTH: f32 = 240.0;

// Typography sizes (docs/06_Design_System.md)
pub const TEXT_TITLE: f32 = 18.0;
pub const TEXT_BODY: f32 = 14.0;
pub const TEXT_META: f32 = 12.0;

pub fn app_theme() -> Theme {
    Theme::custom(
        "VidKatalog Dark".to_string(),
        Palette {
            background: BG_PRIMARY,
            text: TEXT_PRIMARY,
            primary: ACCENT_RED,
            success: STATUS_OK,
            warning: FAVORITE_AMBER,
            danger: ACCENT_RED,
        },
    )
}

pub fn brand_logo_container_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb8(0x23, 0x28, 0x2E).into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(RADIUS_MD),
        },
        ..Default::default()
    }
}

pub fn splash_root_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb8(0x23, 0x28, 0x2E).into()),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn splash_progress_bar_style(_theme: &Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: Color::from_rgb8(0x16, 0x1A, 0x1F).into(),
        bar: Color::from_rgb8(0x1F, 0xB5, 0xC9).into(),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(999.0),
        },
    }
}

pub fn app_root_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_PRIMARY.into()),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn top_bar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_SURFACE.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_SURFACE.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_SURFACE.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(RADIUS_MD),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 6.0,
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn selected_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb8(0x22, 0x1A, 0x1E).into()),
        border: Border {
            color: ACCENT_RED,
            width: 1.5,
            radius: Radius::from(RADIUS_MD),
        },
        shadow: Shadow {
            color: Color::from_rgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.20),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn player_stage_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::BLACK.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(RADIUS_MD),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn modal_backdrop_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.72).into()),
        ..Default::default()
    }
}

pub fn modal_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_SURFACE.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(12.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn inset_panel_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_PRIMARY.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        text_color: Some(TEXT_SECONDARY),
        ..Default::default()
    }
}

pub fn thumbnail_placeholder_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_HOVER.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        text_color: Some(TEXT_SECONDARY),
        ..Default::default()
    }
}

pub fn duration_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(15.0 / 255.0, 17.0 / 255.0, 21.0 / 255.0, 0.88).into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(4.0),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn pill_neutral_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_HOVER.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        text_color: Some(TEXT_SECONDARY),
        ..Default::default()
    }
}

pub fn pill_ok_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(STATUS_OK_SOFT.into()),
        border: Border {
            color: Color::from_rgba(16.0 / 255.0, 185.0 / 255.0, 129.0 / 255.0, 0.35),
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        text_color: Some(STATUS_OK),
        ..Default::default()
    }
}

pub fn pill_accent_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(ACCENT_RED_SOFT.into()),
        border: Border {
            color: Color::from_rgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.4),
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn pill_favorite_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(FAVORITE_AMBER_SOFT.into()),
        border: Border {
            color: Color::from_rgba(245.0 / 255.0, 158.0 / 255.0, 11.0 / 255.0, 0.4),
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        text_color: Some(FAVORITE_AMBER),
        ..Default::default()
    }
}

pub fn toast_style(is_error: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(if is_error {
            ACCENT_RED_SOFT.into()
        } else {
            STATUS_OK_SOFT.into()
        }),
        border: Border {
            color: if is_error { ACCENT_RED } else { STATUS_OK },
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn primary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => ACCENT_RED_HOVER,
        button::Status::Disabled => BG_HOVER,
        button::Status::Active => ACCENT_RED,
    };

    button::Style {
        background: Some(background.into()),
        text_color: if matches!(status, button::Status::Disabled) {
            TEXT_SECONDARY
        } else {
            TEXT_PRIMARY
        },
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(RADIUS_MD),
        },
        ..Default::default()
    }
}

pub fn secondary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => BG_HOVER,
        _ => BG_SURFACE,
    };

    button::Style {
        background: Some(background.into()),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: Radius::from(RADIUS_MD),
        },
        ..Default::default()
    }
}

pub fn nav_item_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let background = if active {
            Some(ACCENT_RED_SOFT.into())
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(BG_HOVER.into())
        } else {
            None
        };

        button::Style {
            background,
            text_color: if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
            border: Border {
                color: if active {
                    Color::from_rgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.45)
                } else {
                    Color::TRANSPARENT
                },
                width: if active { 1.0 } else { 0.0 },
                radius: Radius::from(RADIUS_SM),
            },
            ..Default::default()
        }
    }
}

pub fn icon_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: if hovered { Some(BG_HOVER.into()) } else { None },
        text_color: if hovered {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        },
        border: Border {
            color: if hovered {
                BORDER_SUBTLE
            } else {
                Color::TRANSPARENT
            },
            width: if hovered { 1.0 } else { 0.0 },
            radius: Radius::from(RADIUS_SM),
        },
        ..Default::default()
    }
}

pub fn danger_icon_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: if hovered {
            Some(ACCENT_RED_SOFT.into())
        } else {
            None
        },
        text_color: if hovered { ACCENT_RED } else { TEXT_SECONDARY },
        border: Border {
            color: if hovered {
                Color::from_rgba(239.0 / 255.0, 68.0 / 255.0, 68.0 / 255.0, 0.45)
            } else {
                Color::TRANSPARENT
            },
            width: if hovered { 1.0 } else { 0.0 },
            radius: Radius::from(RADIUS_SM),
        },
        ..Default::default()
    }
}

pub fn favorite_button_style(
    is_favorite: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if is_favorite {
                Some(FAVORITE_AMBER_SOFT.into())
            } else if hovered {
                Some(BG_HOVER.into())
            } else {
                None
            },
            text_color: if is_favorite {
                FAVORITE_AMBER
            } else if hovered {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            border: Border {
                color: if is_favorite {
                    Color::from_rgba(245.0 / 255.0, 158.0 / 255.0, 11.0 / 255.0, 0.4)
                } else if hovered {
                    BORDER_SUBTLE
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: Radius::from(RADIUS_SM),
            },
            ..Default::default()
        }
    }
}

pub fn search_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => ACCENT_RED,
        text_input::Status::Hovered => TEXT_SECONDARY,
        _ => BORDER_SUBTLE,
    };

    text_input::Style {
        background: BG_HOVER.into(),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(RADIUS_MD),
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_SECONDARY,
        value: TEXT_PRIMARY,
        selection: ACCENT_RED_SOFT,
    }
}

pub fn folder_pick_list_style(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Hovered | pick_list::Status::Opened { .. } => ACCENT_RED,
        pick_list::Status::Active => BORDER_SUBTLE,
    };

    pick_list::Style {
        text_color: TEXT_SECONDARY,
        placeholder_color: TEXT_SECONDARY,
        handle_color: TEXT_SECONDARY,
        background: BG_HOVER.into(),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
    }
}

pub fn tag_chip_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(if active {
                ACCENT_RED_SOFT.into()
            } else if hovered {
                BG_HOVER.into()
            } else {
                BG_PRIMARY.into()
            }),
            text_color: if active || hovered {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            border: Border {
                color: if active {
                    ACCENT_RED
                } else if hovered {
                    TEXT_SECONDARY
                } else {
                    BORDER_SUBTLE
                },
                width: 1.0,
                radius: Radius::from(RADIUS_SM),
            },
            ..Default::default()
        }
    }
}

pub fn notes_editor_style(_theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let border_color = match status {
        text_editor::Status::Focused { .. } => ACCENT_RED,
        text_editor::Status::Hovered => TEXT_SECONDARY,
        _ => BORDER_SUBTLE,
    };

    text_editor::Style {
        background: BG_PRIMARY.into(),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        placeholder: TEXT_SECONDARY,
        value: TEXT_PRIMARY,
        selection: ACCENT_RED_SOFT,
    }
}

pub fn subtle_rule_style(_theme: &Theme) -> rule::Style {
    rule::Style {
        color: BORDER_SUBTLE,
        radius: Radius::from(0.0),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn subtle_scrollable_style(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    style.vertical_rail.background = None;
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = BORDER_SUBTLE.into();
    style.vertical_rail.scroller.border = Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: Radius::from(4.0),
    };
    style
}

pub fn subtitle_overlay_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.82).into()),
        text_color: Some(Color::WHITE),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            width: 1.0,
            radius: Radius::from(RADIUS_SM),
        },
        ..Default::default()
    }
}
