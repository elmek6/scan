//! The settings column at the left, with the Prescan bar under it.

use iced::widget::{
    Column, button, column, container, row, scrollable, space, text, text::Wrapping,
};
use iced::{Alignment, Element, Length, Padding};

use crate::action::Action;
use crate::icons::icon;
use crate::look::{self, TEXT};
use crate::sections::Part;
use crate::widgets::{
    self, BUTTON, check, combo, edit, label, slide, spin, tool_button, weak, with_tip, words,
};
use crate::window::{CropField, MainWindow, Message, Popup, SpinId};

/// The height of the bar under the column.
const BAR: f32 = 44.0;
/// The width of the labels before the crop box fields.
const CROP_LABEL: f32 = 68.0;
/// The width of the labels of the Color section (the longest is "B/W threshold:").
const COLOR_LABEL: f32 = 95.0;
/// The width of the Gamma box.
const GAMMA: f32 = 80.0;

/// Draws it.
pub fn view(window: &MainWindow) -> Element<'_, Message> {
    let inside = column![
        input(window),
        section(window, Part::Filter, window.filter_opened, filter),
        section(window, Part::Crop, window.crop_opened, crop),
        section(window, Part::Color, window.color_opened, color),
    ]
    .spacing(6)
    .padding(6)
    .width(Length::Fill);
    let bar = scrollable::Scrollbar::new()
        .width(8)
        .scroller_width(8)
        .spacing(0);
    let settings = scrollable(inside)
        .direction(scrollable::Direction::Vertical(bar))
        .height(Length::Fill)
        .width(Length::Fill);
    container(column![settings, prescan(window)])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(look::ground(look::WINDOW))
        .into()
}

/// The scanner, its warning and the colour mode.
fn input(window: &MainWindow) -> Element<'_, Message> {
    let scanner = row![
        combo(
            &window.device_items,
            window.device_index,
            Length::Fill,
            true,
            Message::Device,
        ),
        tool_button(
            icon("arrow_refresh").as_ref(),
            "",
            "Find scanners again",
            true,
            false,
            Message::RefreshDevices,
            None,
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    let mut all = column![words("Scanner:"), scanner].spacing(6);
    if window.device_trouble && !window.device_note.is_empty() {
        all = all.push(words(window.device_note.as_str()).color(look::TROUBLE));
    }
    all.push(words("Mode:"))
        .push(combo(
            &window.mode_items,
            window.mode_index,
            Length::Fill,
            true,
            Message::Mode,
        ))
        .into()
}

/// A part that opens and closes under its title.
fn section<'a>(
    window: &'a MainWindow,
    part: Part,
    opened: bool,
    body: fn(&'a MainWindow) -> Column<'a, Message>,
) -> Element<'a, Message> {
    let line = container(space())
        .width(Length::Fill)
        .height(1)
        .style(look::ground(look::SEPARATOR));
    let arrow = text(if opened { "\u{25be}" } else { "\u{25b8}" })
        .size(TEXT)
        .color(look::WEAK);
    let title = row![widgets::bold(part.title()), arrow]
        .spacing(4)
        .align_y(Alignment::Center);
    let header = button(container(title).center_y(Length::Fill))
        .padding(Padding::ZERO.left(2))
        .width(Length::Fill)
        .height(25)
        .style(|_, _| button::Style {
            text_color: look::INK,
            ..button::Style::default()
        })
        .on_press(Message::Section(part));
    let mut all = column![line, space().height(3), header].width(Length::Fill);
    if opened {
        all = all.push(body(window).spacing(4).width(Length::Fill));
    }
    all.into()
}

fn filter(window: &MainWindow) -> Column<'_, Message> {
    column![
        check(
            "Descreen (printed pictures)",
            window.descreen,
            true,
            Message::Descreen,
        ),
        words("Sharpen:"),
        combo(
            &window.sharpen_items,
            window.sharpen_index,
            Length::Fill,
            true,
            Message::Sharpen,
        ),
    ]
}

fn crop(window: &MainWindow) -> Column<'_, Message> {
    let mut all = column![
        words("Crop size:"),
        combo(
            &window.crop_size_items,
            window.crop_size_index,
            Length::Fill,
            true,
            Message::CropSize,
        ),
    ];
    for (name, value, field) in [
        ("X offset:", &window.crop_x, CropField::X),
        ("Y offset:", &window.crop_y, CropField::Y),
        ("Width:", &window.crop_w, CropField::W),
        ("Height:", &window.crop_h, CropField::H),
    ] {
        let typed = move |so_far| Message::CropTyped(field, so_far);
        all = all.push(
            row![
                label(name, CROP_LABEL),
                edit(value, Length::Fill, true, typed)
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        );
    }
    let buttons = row![
        snug(
            "Find originals now",
            Message::Command(Action::FindOriginals)
        ),
        snug("Whole bed", Message::Command(Action::WholeBed)),
    ]
    .spacing(4)
    .wrap();
    all.push(buttons).push(weak(window.crop_info.as_str()))
}

/// A push button only as wide as its words: two of them must fit side by side in the column,
/// which the 88 px minimum of `widgets::push` does not allow.
fn snug<'a>(what: &'a str, press: Message) -> Element<'a, Message> {
    button(container(text(what).size(TEXT).wrapping(Wrapping::None)).center_y(Length::Fill))
        .padding([0, 10])
        .height(BUTTON)
        .style(look::push(false))
        .on_press(press)
        .into()
}

fn color(window: &MainWindow) -> Column<'_, Message> {
    column![
        words("Color balance:"),
        combo(
            &window.balance_items,
            window.balance_index,
            Length::Fill,
            true,
            Message::Balance,
        ),
        check("Auto levels", window.auto_levels, true, Message::AutoLevels),
        line(
            "Brightness:",
            slide(-100..=100, window.brightness, Message::Brightness)
        ),
        line(
            "Contrast:",
            slide(-100..=100, window.contrast, Message::Contrast)
        ),
        line("Gamma:", spin(window, SpinId::Gamma, GAMMA, true)),
        line(
            "B/W threshold:",
            slide(1..=254, window.threshold, Message::Threshold)
        ),
        check(
            "Negative (invert colors)",
            window.invert,
            true,
            Message::Invert,
        ),
        widgets::push("Reset colors", None, true, false, Message::ResetColors),
    ]
}

/// A label of the Color section before its control.
fn line<'a>(name: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    row![label(name, COLOR_LABEL), control]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

/// The Prescan bar: the wide button and the gear.
fn prescan(window: &MainWindow) -> Element<'_, Message> {
    let face = row![
        widgets::icon(icon("scanner").as_ref(), 24.0, window.prescan_enabled),
        text(window.prescan_label.as_str())
            .size(TEXT)
            .font(look::BOLD)
            .wrapping(Wrapping::None),
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    let go = button(container(face).center(Length::Fill).clip(true))
        .padding(3)
        .width(Length::Fill)
        .height(widgets::TOOL)
        .style(look::flat(false))
        .on_press_maybe(window.prescan_enabled.then_some(Message::PrescanPressed));
    let divider = container(space())
        .width(1)
        .height(Length::Fill)
        .style(look::ground(look::SEPARATOR));
    let gear = tool_button(
        icon("cog").as_ref(),
        "",
        "Prescan (then scan the crop box) or scan the whole bed, and at which resolution",
        window.prescan_menu_enabled,
        false,
        Message::OpenPopup(Popup::Prescan),
        None,
    );
    container(
        row![with_tip(go, window.prescan_tip.as_str()), divider, gear].align_y(Alignment::Center),
    )
    .padding(2)
    .width(Length::Fill)
    .height(BAR)
    .style(look::framed(look::PANEL, look::BUTTON_EDGE, 0.0))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless::{app, shoot, tell};

    fn open_all() -> [Message; 3] {
        Part::ALL.map(Message::Section)
    }

    #[test]
    fn pictures_of_the_column() {
        let mut plain = app(false);
        shoot(&mut plain, "side_empty");

        let mut all = app(true);
        all.window.height = 1100.0;
        tell(&mut all, open_all());
        shoot(&mut all, "side_all");
        for (width, name) in [(160.0, "side_160"), (400.0, "side_400")] {
            all.window.left_width = width;
            shoot(&mut all, name);
        }

        all.window.left_width = 250.0;
        all.window.height = 620.0;
        all.window.device_trouble = true;
        all.window.device_note =
            "No scanner found. Check the cable and press the refresh button.".to_owned();
        all.window.device_items =
            vec!["Canon imageCLASS MF642C/643C/644C (USB, a very long name)".to_owned()];
        shoot(&mut all, "side_trouble");
    }
}
