#![allow(dead_code)]

use iced::widget::{button, container, pick_list, progress_bar, slider, text_editor, text_input};
use iced::{Background, Border, Color, Shadow};

pub const CRUST: Color = Color::from_rgb(0.067, 0.067, 0.106);
pub const MANTLE: Color = Color::from_rgb(0.094, 0.094, 0.145);
pub const BASE: Color = Color::from_rgb(0.118, 0.118, 0.180);
pub const SURFACE0: Color = Color::from_rgb(0.192, 0.196, 0.267);
pub const SURFACE1: Color = Color::from_rgb(0.271, 0.278, 0.353);
pub const TEXT: Color = Color::from_rgb(0.804, 0.839, 0.957);
pub const SUBTEXT: Color = Color::from_rgb(0.651, 0.678, 0.784);
pub const OVERLAY: Color = Color::from_rgb(0.424, 0.439, 0.525);
pub const ACCENT: Color = Color::from_rgb(0.796, 0.651, 0.969);
pub const ACCENT_HOVER: Color = Color::from_rgb(0.85, 0.73, 0.98);
pub const ACCENT_PRESSED: Color = Color::from_rgb(0.72, 0.58, 0.90);
pub const GREEN: Color = Color::from_rgb(0.651, 0.890, 0.631);
pub const RED: Color = Color::from_rgb(0.953, 0.545, 0.659);

pub const BLUE: Color = Color::from_rgb(0.537, 0.706, 0.980);

fn border(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

pub fn container_card(bg: Color, border_color: Color, text_color: Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(bg)),
        border: border(border_color, 1.0, radius),
        text_color: Some(text_color),
        shadow: Shadow::default(),
    }
}

pub fn tiled_card(_theme: &iced::Theme) -> container::Style {
    container_card(MANTLE, SURFACE0, TEXT, 8.0)
}

pub fn active_card(_theme: &iced::Theme) -> container::Style {
    container_card(BASE, ACCENT, TEXT, 8.0)
}

pub fn pill_badge(_theme: &iced::Theme) -> container::Style {
    container_card(SURFACE0, Color::TRANSPARENT, SUBTEXT, 12.0)
}

fn button_style(bg: Color, text: Color, border_color: Color, border_width: f32) -> button::Style {
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: text,
        border: border(border_color, border_width, 6.0),
        shadow: Shadow::default(),
    }
}

pub fn primary_btn(_theme: &iced::Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => button_style(ACCENT_HOVER, CRUST, Color::TRANSPARENT, 0.0),
        button::Status::Pressed => button_style(ACCENT_PRESSED, CRUST, Color::TRANSPARENT, 0.0),
        button::Status::Disabled => button_style(SURFACE0, OVERLAY, SURFACE1, 1.0),
        _ => button_style(ACCENT, CRUST, Color::TRANSPARENT, 0.0),
    }
}

pub fn secondary_btn(_theme: &iced::Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => button_style(SURFACE1, TEXT, ACCENT, 1.0),
        button::Status::Pressed => button_style(Color::from_rgb(0.23, 0.23, 0.33), TEXT, SURFACE1, 1.0),
        button::Status::Disabled => button_style(SURFACE0, OVERLAY, SURFACE0, 1.0),
        _ => button_style(SURFACE0, TEXT, SURFACE1, 1.0),
    }
}

pub fn active_chapter_btn(_theme: &iced::Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => button_style(SURFACE0, ACCENT, ACCENT, 1.0),
        _ => button_style(BASE, ACCENT, ACCENT, 1.0),
    }
}

pub fn success_btn(_theme: &iced::Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => button_style(Color::from_rgb(0.73, 0.93, 0.71), CRUST, Color::TRANSPARENT, 0.0),
        button::Status::Pressed => button_style(Color::from_rgb(0.55, 0.80, 0.53), CRUST, Color::TRANSPARENT, 0.0),
        button::Status::Disabled => button_style(SURFACE0, OVERLAY, SURFACE1, 1.0),
        _ => button_style(GREEN, CRUST, Color::TRANSPARENT, 0.0),
    }
}

pub fn danger_btn(_theme: &iced::Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => button_style(Color::from_rgb(0.98, 0.65, 0.74), CRUST, Color::TRANSPARENT, 0.0),
        button::Status::Pressed => button_style(Color::from_rgb(0.85, 0.45, 0.56), CRUST, Color::TRANSPARENT, 0.0),
        button::Status::Disabled => button_style(SURFACE0, OVERLAY, SURFACE1, 1.0),
        _ => button_style(RED, CRUST, Color::TRANSPARENT, 0.0),
    }
}

pub fn tts_input(_theme: &iced::Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused => ACCENT,
        text_input::Status::Hovered => SURFACE1,
        _ => SURFACE0,
    };
    text_input::Style {
        background: Background::Color(BASE),
        border: border(border_color, 1.0, 6.0),
        icon: SUBTEXT,
        placeholder: OVERLAY,
        value: TEXT,
        selection: ACCENT,
    }
}

pub fn tts_pick_list(_theme: &iced::Theme, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Hovered | pick_list::Status::Opened => ACCENT,
        _ => SURFACE1,
    };
    pick_list::Style {
        text_color: TEXT,
        placeholder_color: SUBTEXT,
        handle_color: ACCENT,
        background: Background::Color(SURFACE0),
        border: border(border_color, 1.0, 6.0),
    }
}

pub fn tts_slider(_theme: &iced::Theme, status: slider::Status) -> slider::Style {
    let handle_color = match status {
        slider::Status::Hovered | slider::Status::Dragged => ACCENT_HOVER,
        _ => ACCENT,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(ACCENT), Background::Color(SURFACE0)),
            width: 4.0,
            border: border(Color::TRANSPARENT, 0.0, 2.0),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 7.0 },
            background: Background::Color(handle_color),
            border_width: 1.5,
            border_color: CRUST,
        },
    }
}

pub fn tts_progress(_theme: &iced::Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: Background::Color(SURFACE0),
        bar: Background::Color(ACCENT),
        border: border(Color::TRANSPARENT, 0.0, 4.0),
    }
}

pub fn tts_editor(_theme: &iced::Theme, status: text_editor::Status) -> text_editor::Style {
    let border_color = match status {
        text_editor::Status::Focused => ACCENT,
        text_editor::Status::Hovered => SURFACE1,
        _ => SURFACE0,
    };
    text_editor::Style {
        background: Background::Color(BASE),
        border: border(border_color, 1.0, 6.0),
        icon: SUBTEXT,
        placeholder: OVERLAY,
        value: TEXT,
        selection: SURFACE1,
    }
}
