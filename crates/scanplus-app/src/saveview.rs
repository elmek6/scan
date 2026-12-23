//! The Save page, the Settings window and the number question.

use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Theme};

use crate::app::NUMBER_ID;
use crate::icons;
use crate::look;
use crate::widgets::{self as ui, bold, choice, edit, label, push, weak, words};
use crate::window::{MainWindow, Message, SpinId};

/// The ground around the Save page.
const SAVE_GROUND: Color = Color::from_rgb8(0x6e, 0x6e, 0x6e);
/// The edge of the Save page.
const SAVE_EDGE: Color = Color::from_rgb8(0x3c, 0x3c, 0x3c);
/// The widest the Save page gets.
const SAVE_WIDTH: f32 = 640.0;
/// The titles of the tabs, in the order of `save_tab`.
const TABS: [&str; 4] = ["PDF", "JPEG", "TIFF", "PNG"];
/// The height of the tabs' titles.
const TAB_TITLE: f32 = 28.0;
/// The height of a tab's page.
const TAB_PAGE: f32 = 116.0;
/// The height of a line in the list of files.
const FILE_LINE: f32 = 21.0;
/// The width of the labels on the Save page.
const SAVE_LABEL: f32 = 75.0;
/// The width of the labels in Settings.
const SETTINGS_LABEL: f32 = 130.0;

/// Draws the Save page over the whole area it is given; it scrolls when the area is too low.
pub fn save_page(window: &MainWindow) -> Element<'_, Message> {
    let page = column![
        bold("Save Scans").size(16),
        words(window.save_which.as_str()),
        tabs(window),
        folder_row(window),
        files_row(window),
        save_buttons(window),
    ]
    .spacing(10);
    let framed = container(page)
        .padding([16, 20])
        .width(Length::Fill)
        .max_width(SAVE_WIDTH)
        .style(save_frame);
    let placed = container(framed).center_x(Length::Fill).padding(Padding {
        top: 40.0,
        right: 24.0,
        bottom: 12.0,
        left: 24.0,
    });
    container(scrollable(placed).width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(look::ground(SAVE_GROUND))
        .into()
}

/// The look of the Save page's own frame.
fn save_frame(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(look::WINDOW)),
        text_color: Some(look::INK),
        border: Border {
            color: SAVE_EDGE,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..container::Style::default()
    }
}

/// The titles of the formats and the page of the chosen one.
fn tabs(window: &MainWindow) -> Element<'_, Message> {
    let mut titles = row![];
    for (at, title) in TABS.into_iter().enumerate() {
        titles = titles.push(tab_title(title, at, window.save_tab == at));
    }
    let page = match window.save_tab {
        1 => jpeg_page(window),
        2 => tiff_page(window),
        3 => column![weak("One PNG file for each scan (lossless).")].into(),
        _ => pdf_page(window),
    };
    let page = container(page)
        .padding(10)
        .width(Length::Fill)
        .height(TAB_PAGE)
        .style(look::framed(look::PANEL, look::SEPARATOR, 0.0));
    column![titles, page].into()
}

/// One title above the tabs' page.
fn tab_title(title: &str, at: usize, chosen: bool) -> Element<'_, Message> {
    let face = container(words(title))
        .center_x(Length::Fill)
        .center_y(Length::Fill);
    button(face)
        .padding(0)
        .width(64)
        .height(TAB_TITLE)
        .style(move |_: &Theme, status| {
            let back = if chosen {
                look::PANEL
            } else if status == button::Status::Hovered {
                look::HOVER
            } else {
                look::BUTTON
            };
            button::Style {
                background: Some(Background::Color(back)),
                text_color: look::INK,
                border: Border {
                    color: look::SEPARATOR,
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..button::Style::default()
            }
        })
        .on_press(Message::SaveTab(at))
        .into()
}

fn pdf_page(window: &MainWindow) -> Element<'_, Message> {
    column![
        choice(
            "All scans in one PDF file",
            window.save_pdf_one,
            Message::SavePdfOne(true)
        ),
        choice(
            "One PDF file for each scan",
            !window.save_pdf_one,
            Message::SavePdfOne(false)
        ),
    ]
    .spacing(6)
    .into()
}

fn jpeg_page(window: &MainWindow) -> Element<'_, Message> {
    let quality = row![
        words("Quality:"),
        ui::spin(window, SpinId::SaveQuality, 110.0, true),
        words("%"),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    column![
        quality,
        weak("One JPEG file for each scan. Higher quality gives bigger files."),
    ]
    .spacing(6)
    .into()
}

fn tiff_page(window: &MainWindow) -> Element<'_, Message> {
    let compression = row![
        words("Compression:"),
        ui::combo(
            &window.tiff_items,
            window.save_tiff_index,
            140,
            true,
            Message::SaveTiff
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    column![
        compression,
        choice(
            "All scans in one TIFF file",
            window.save_tiff_one,
            Message::SaveTiffOne(true)
        ),
        choice(
            "One TIFF file for each scan",
            !window.save_tiff_one,
            Message::SaveTiffOne(false)
        ),
    ]
    .spacing(6)
    .into()
}

/// The button that opens Windows' folder window.
fn folder_button<'a>(press: Message) -> Element<'a, Message> {
    ui::icon_button(
        icons::icon("folder").as_ref(),
        24.0,
        "Choose folder",
        true,
        press,
    )
}

fn folder_row(window: &MainWindow) -> Element<'_, Message> {
    row![
        label("Folder:", SAVE_LABEL),
        edit(&window.save_folder, Length::Fill, true, Message::SaveFolder),
        folder_button(Message::SaveBrowse),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// All the names to be written, six lines high, scrolled.
fn files_row(window: &MainWindow) -> Element<'_, Message> {
    let mut names = column![].width(Length::Fill);
    for name in &window.save_files {
        let line = words(name.as_str()).wrapping(text::Wrapping::None);
        names = names.push(
            container(line)
                .padding([0, 4])
                .width(Length::Fill)
                .center_y(FILE_LINE)
                .clip(true),
        );
    }
    let lines = window.save_files.len().clamp(1, 6) as f32;
    let list = container(scrollable(names).height(Length::Fill))
        .padding(1)
        .width(Length::Fill)
        .height(lines * FILE_LINE + 6.0)
        .style(look::framed(look::PANEL, look::BUTTON_EDGE, 0.0));
    row![label(&window.save_files_label, SAVE_LABEL), list]
        .spacing(6)
        .into()
}

fn save_buttons(window: &MainWindow) -> Element<'_, Message> {
    let disk = icons::icon("diskette");
    row![
        push(
            "Save As...",
            disk.as_ref(),
            window.save_as_enabled,
            false,
            Message::SaveAs
        ),
        Space::new().width(Length::Fill),
        push("Save", disk.as_ref(), true, true, Message::SaveGo),
        push("Cancel", None, true, false, Message::SaveCancel),
    ]
    .spacing(6)
    .into()
}

/// Draws the Settings window over the main one.
pub fn settings(window: &MainWindow) -> Element<'_, Message> {
    let remember = window.settings_remember;
    let inside = column![
        bold("Settings").size(15),
        bold("When Scan+ starts"),
        choice(
            "Scan 300 dpi (full scan of the whole bed)",
            !remember,
            Message::SettingsRemember(false)
        ),
        choice(
            "The last Prescan / Scan choice",
            remember,
            Message::SettingsRemember(true)
        ),
        bold("Saving"),
        setting(
            "Folder:",
            row![
                edit(
                    &window.settings_folder,
                    Length::Fill,
                    true,
                    Message::SettingsFolder
                ),
                folder_button(Message::SettingsBrowse),
            ]
        ),
        setting(
            "JPEG quality:",
            row![
                ui::spin(window, SpinId::SettingsQuality, 110.0, true),
                words("%"),
            ]
        ),
        setting(
            "TIFF compression:",
            row![ui::combo(
                &window.tiff_items,
                window.settings_tiff,
                140,
                true,
                Message::SettingsTiff
            )]
        ),
        bold("Rulers"),
        setting(
            "Percentage:",
            row![
                edit(
                    &window.settings_percent,
                    110,
                    true,
                    Message::SettingsPercent
                ),
                words("%"),
            ]
        ),
        weak(
            "How big the scanner draws the original, e.g. 100.20 %: rulers measure with it. \
             Not 100 %: new rulers use it at once and show \"Ruler (override)\"."
        ),
        container(answers(
            Message::SettingsDone(true),
            Message::SettingsDone(false)
        ))
        .padding(Padding::ZERO.top(6)),
    ]
    .spacing(6)
    .padding(14);
    ui::modal(window, 540.0, inside)
}

/// A line of Settings: its label, then its boxes.
fn setting<'a>(
    what: &'a str,
    boxes: iced::widget::Row<'a, Message>,
) -> iced::widget::Row<'a, Message> {
    row![
        label(what, SETTINGS_LABEL),
        boxes.spacing(6).align_y(Alignment::Center)
    ]
    .spacing(6)
    .align_y(Alignment::Center)
}

/// OK and Cancel at the right.
fn answers<'a>(ok: Message, cancel: Message) -> Element<'a, Message> {
    row![
        Space::new().width(Length::Fill),
        push("OK", None, true, true, ok),
        push("Cancel", None, true, false, cancel),
    ]
    .spacing(6)
    .into()
}

/// Draws the number question over the main window.
pub fn number(window: &MainWindow) -> Element<'_, Message> {
    let typed = edit(&window.number_text, Length::Fill, true, Message::NumberText)
        .id(NUMBER_ID)
        .on_submit(Message::NumberDone(true));
    let inside = column![
        bold(window.number_title.as_str()),
        words(window.number_label.as_str()),
        typed,
        answers(Message::NumberDone(true), Message::NumberDone(false)),
    ]
    .spacing(8)
    .padding(12);
    ui::modal(window, 400.0, inside)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::headless::{app, shoot, tell};

    #[test]
    fn the_save_page_can_be_drawn() {
        let mut app = app(true);
        tell(
            &mut app,
            [Message::CropPlus, Message::Command(Action::Save)],
        );
        assert!(app.window.save_visible);
        for (tab, name) in TABS.into_iter().enumerate() {
            tell(&mut app, [Message::SaveTab(tab)]);
            shoot(&mut app, &format!("save_{name}"));
        }
        tell(&mut app, [Message::SaveTab(0), Message::SavePdfOne(false)]);
        shoot(&mut app, "save_each");
        app.window.save_files = (1..=30).map(|n| format!("Scan {n:03}.pdf")).collect();
        app.window.save_files_label = "Files (30):".to_owned();
        shoot(&mut app, "save_many_820");
        app.window.width = 900.0;
        app.window.height = 560.0;
        shoot(&mut app, "save_many_560");
        app.window.height = 300.0;
        shoot(&mut app, "save_low");
    }

    #[test]
    fn settings_and_number_can_be_drawn() {
        let mut app = app(true);
        tell(&mut app, [Message::Command(Action::Settings)]);
        assert!(app.window.settings_visible);
        shoot(&mut app, "settings");
        app.window.width = 900.0;
        app.window.height = 560.0;
        shoot(&mut app, "settings_small");
        tell(&mut app, [Message::SettingsDone(false)]);
        app.window.number_visible = true;
        app.window.number_title = "Calibrate".to_owned();
        app.window.number_label =
            "How long is the drawn line really, in mm? The rulers measure with it from now on."
                .to_owned();
        app.window.number_text = "100.00".to_owned();
        shoot(&mut app, "number");
    }
}
