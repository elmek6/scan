//! The colours and widget styles of the window: ScanIt's own Windows look.

use iced::overlay::menu;
use iced::widget::{button, checkbox, container, pick_list, radio, slider, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

/// The program's typeface.
pub const FONT: iced::Font = iced::Font::with_name("Segoe UI");
/// The same, bold.
pub const BOLD: iced::Font = iced::Font {
    weight: iced::font::Weight::Bold,
    ..FONT
};
/// The size of ordinary text (as in PDF Touch+).
pub const TEXT: f32 = 14.0;
/// The numbers of the coordinate rulers: the smallest text there is.
pub const SMALL: f32 = 12.0;
/// The width a letter of ordinary text takes, about.
pub const LETTER: f32 = 7.6;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

/// The window's ground.
pub const WINDOW: Color = rgb(0xf0, 0xf0, 0xf0);
/// Lists, menus and boxes to type in.
pub const PANEL: Color = Color::WHITE;
/// A push button.
pub const BUTTON: Color = rgb(0xe1, 0xe1, 0xe1);
/// The edge of buttons and boxes.
pub const BUTTON_EDGE: Color = rgb(0xad, 0xad, 0xad);
/// Under the mouse.
pub const HOVER: Color = rgb(0xe5, 0xf1, 0xfb);
/// The edge of what is under the mouse.
pub const HOVER_EDGE: Color = rgb(0x00, 0x78, 0xd7);
/// Pressed or chosen.
pub const PRESSED: Color = rgb(0xcc, 0xe4, 0xf7);
/// Dividing lines and frames.
pub const SEPARATOR: Color = rgb(0xc0, 0xc0, 0xc0);
/// Text.
pub const INK: Color = Color::BLACK;
/// Side notes.
pub const WEAK: Color = rgb(0x60, 0x60, 0x60);
/// Text that cannot be used now.
pub const DISABLED: Color = rgb(0x9a, 0x9a, 0x9a);
/// The accent.
pub const ACCENT: Color = HOVER_EDGE;
/// Something is wrong.
pub const TROUBLE: Color = rgb(0xaa, 0x00, 0x00);
/// A group's own card.
pub const MOTHER: Color = rgb(0xdb, 0xe8, 0xf6);

fn edge(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

/// A flat surface.
pub fn ground(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(color)),
        text_color: Some(INK),
        ..container::Style::default()
    }
}

/// A surface with a thin edge.
pub fn framed(color: Color, line: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(color)),
        text_color: Some(INK),
        border: edge(line, 1.0, radius),
        ..container::Style::default()
    }
}

/// A window laid over the main one.
pub fn floating(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(WINDOW)),
        text_color: Some(INK),
        border: edge(BUTTON_EDGE, 1.0, 0.0),
        shadow: Shadow {
            color: Color::from_rgba8(0, 0, 0, 0.38),
            offset: Vector::ZERO,
            blur_radius: 12.0,
        },
        ..container::Style::default()
    }
}

/// A small note under the mouse.
pub fn note(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(rgb(0xff, 0xff, 0xe1))),
        text_color: Some(INK),
        border: edge(rgb(0x76, 0x76, 0x76), 1.0, 0.0),
        ..container::Style::default()
    }
}

/// A toolbar button: flat until the mouse is over it; `on` keeps it pressed-looking.
pub fn flat(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (back, line) = match status {
            button::Status::Pressed => (PRESSED, HOVER_EDGE),
            button::Status::Hovered => (HOVER, HOVER_EDGE),
            _ if on => (PRESSED, BUTTON_EDGE),
            _ => (Color::TRANSPARENT, Color::TRANSPARENT),
        };
        button::Style {
            background: Some(Background::Color(back)),
            text_color: if status == button::Status::Disabled {
                DISABLED
            } else {
                INK
            },
            border: edge(line, 1.0, 2.0),
            ..button::Style::default()
        }
    }
}

/// A line of a menu.
pub fn line(_: &Theme, status: button::Status) -> button::Style {
    button::Style {
        background: matches!(status, button::Status::Hovered | button::Status::Pressed)
            .then_some(Background::Color(HOVER)),
        text_color: if status == button::Status::Disabled {
            DISABLED
        } else {
            INK
        },
        ..button::Style::default()
    }
}

/// A push button; `primary` is the default answer.
pub fn push(primary: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let disabled = status == button::Status::Disabled;
        let hovered = status == button::Status::Hovered;
        let back = match status {
            button::Status::Pressed => PRESSED,
            _ if (hovered || primary) && !disabled => HOVER,
            _ => BUTTON,
        };
        let line = if disabled {
            SEPARATOR
        } else if primary || hovered || status == button::Status::Pressed {
            HOVER_EDGE
        } else {
            BUTTON_EDGE
        };
        button::Style {
            background: Some(Background::Color(back)),
            text_color: if disabled { DISABLED } else { INK },
            border: edge(line, 1.0, 2.0),
            ..button::Style::default()
        }
    }
}

/// A box to type in.
pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let disabled = status == text_input::Status::Disabled;
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(if disabled { WINDOW } else { PANEL }),
        border: edge(if focused { HOVER_EDGE } else { BUTTON_EDGE }, 1.0, 0.0),
        icon: WEAK,
        placeholder: WEAK,
        value: if disabled { DISABLED } else { INK },
        selection: PRESSED,
    }
}

/// A drop-down list, closed.
pub fn combo(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    let idle = status == pick_list::Status::Active;
    pick_list::Style {
        text_color: INK,
        placeholder_color: WEAK,
        handle_color: WEAK,
        background: Background::Color(if idle { PANEL } else { HOVER }),
        border: edge(if idle { BUTTON_EDGE } else { HOVER_EDGE }, 1.0, 0.0),
    }
}

/// A drop-down list, open.
pub fn combo_menu(_: &Theme) -> menu::Style {
    menu::Style {
        background: Background::Color(PANEL),
        border: edge(BUTTON_EDGE, 1.0, 0.0),
        text_color: INK,
        selected_text_color: INK,
        selected_background: Background::Color(PRESSED),
        shadow: Shadow::default(),
    }
}

/// A check box.
pub fn check(_: &Theme, status: checkbox::Status) -> checkbox::Style {
    let disabled = matches!(status, checkbox::Status::Disabled { .. });
    let hovered = matches!(status, checkbox::Status::Hovered { .. });
    let ink = if disabled { DISABLED } else { INK };
    checkbox::Style {
        background: Background::Color(if disabled { WINDOW } else { PANEL }),
        icon_color: ink,
        border: edge(if hovered { HOVER_EDGE } else { BUTTON_EDGE }, 1.0, 0.0),
        text_color: Some(ink),
    }
}

/// A round choice.
pub fn round(_: &Theme, status: radio::Status) -> radio::Style {
    radio::Style {
        background: Background::Color(PANEL),
        dot_color: ACCENT,
        border_width: 1.0,
        border_color: if matches!(status, radio::Status::Hovered { .. }) {
            HOVER_EDGE
        } else {
            BUTTON_EDGE
        },
        text_color: Some(INK),
    }
}

/// A slider.
pub fn slide(_: &Theme, status: slider::Status) -> slider::Style {
    slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(ACCENT), Background::Color(SEPARATOR)),
            width: 3.0,
            border: edge(Color::TRANSPARENT, 0.0, 1.5),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 6.0 },
            background: Background::Color(if status == slider::Status::Active {
                PANEL
            } else {
                HOVER
            }),
            border_width: 1.0,
            border_color: ACCENT,
        },
    }
}

/// iced's theme in these colours, for what has no style of its own (scroll bars).
pub fn theme() -> Theme {
    Theme::custom(
        "Scan+",
        iced::theme::Palette {
            background: WINDOW,
            text: INK,
            primary: ACCENT,
            success: rgb(0x2e, 0x9e, 0x44),
            warning: rgb(0xe0, 0xa0, 0x00),
            danger: TROUBLE,
        },
    )
}
