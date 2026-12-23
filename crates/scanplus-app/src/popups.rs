//! The menu bar, the pop-up menus and the status bar.
//!
//! Every title and every line has a fixed size, so where a menu goes is arithmetic, not a
//! measurement.

use iced::widget::image::Handle;
use iced::widget::text::Wrapping;
use iced::widget::{
    Space, button, column, container, mouse_area, row, scrollable, stack, text, tooltip,
};
use iced::{Alignment, Color, Element, Length, Padding, mouse};

use crate::events::{MENU_BAR, STATUS, ZOOMS};
use crate::look::{self, LETTER, TEXT};
use crate::widgets;
use crate::window::{DpiSlot, MainWindow, MenuSlot, Message, Popup};

/// The width a bold letter takes, about.
const BOLD_LETTER: f32 = 8.4;
/// The height of a line of a menu with icons.
const ROW: f32 = 24.0;
/// The height of a line of a resolution menu.
const DPI_ROW: f32 = 24.0;
/// The height of a dividing line.
const DIVIDER: f32 = 7.0;
/// The room round the lines of a menu.
const PAD: f32 = 2.0;
/// The room a menu keeps from the window's right and bottom edge.
const MARGIN: f32 = 4.0;
/// The narrowest menu with icons.
const NARROWEST: f32 = 140.0;
/// The width of the zoom button.
const ZOOM_WIDTH: f32 = 112.0;
/// The width of the zoom button's arrow.
const ZOOM_ARROW: f32 = 14.0;
/// The width of the progress bar.
const PROGRESS: f32 = 120.0;
/// The width of the window that shows how far the printing is.
const PRINTING: f32 = 320.0;
/// The note of the zoom button.
const ZOOM_TIP: &str = "Zoom: 100 % shows each pixel of the picture on one screen pixel (1:1).\n\
     Click: 1:1, click again: back to the zoom before. The arrow: more sizes.";

// ------------------------------------------------------------------ the menu bar

/// The width of a title of the menu bar: its letters and the room round them.
fn title_width(title: &str) -> f32 {
    (title.chars().count() as f32 * LETTER + 16.0).round()
}

/// How far from the window's left edge the title at `at` starts.
fn title_left(window: &MainWindow, at: usize) -> f32 {
    window
        .menus
        .iter()
        .take(at)
        .map(|menu| title_width(menu.title))
        .sum()
}

/// The menu bar.
pub fn bar(window: &MainWindow) -> Element<'_, Message> {
    let titles = window.menus.iter().enumerate().map(|(at, menu)| {
        let open = window.popup == Some(Popup::Bar(at));
        let face = text(menu.title).size(TEXT).wrapping(Wrapping::None);
        let title = button(container(face).center(Length::Fill))
            .padding(0)
            .width(title_width(menu.title))
            .height(MENU_BAR)
            .style(look::flat(open))
            .on_press(Message::BarPressed(at));
        mouse_area(title).on_enter(Message::BarHovered(at)).into()
    });
    let mut line = row(titles);
    // the menu's layer leaves the bar free: the rest of the bar closes the menu itself
    if matches!(window.popup, Some(Popup::Bar(_))) {
        line = line.push(
            mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                .on_press(Message::ClosePopup)
                .on_right_press(Message::ClosePopup),
        );
    }
    container(line)
        .width(Length::Fill)
        .height(MENU_BAR)
        .style(look::ground(look::PANEL))
        .into()
}

// ------------------------------------------------------------------ the status bar

/// What the zoom button says.
fn zoom_words(window: &MainWindow) -> String {
    if window.has_image {
        format!("Zoom {} %", window.pane.percent().round())
    } else {
        "Zoom -".to_owned()
    }
}

/// The warning after a scan failed and the scanner stayed silent: it resets the scanner.
fn stuck<'a>() -> Element<'a, Message> {
    let face = text("\u{26a0} Reset scanner")
        .size(TEXT)
        .font(look::BOLD)
        .color(Color::from_rgb8(0xc0, 0, 0))
        .wrapping(Wrapping::None);
    button(container(face).center_y(Length::Fill))
        .padding([0, 5])
        .height(Length::Fill)
        .style(look::flat(false))
        .on_press(Message::RefreshDevices)
        .into()
}

/// The zoom button: a click is 1:1 (and back), its arrow has more sizes.
fn zoom_button<'a>(window: &MainWindow) -> Element<'a, Message> {
    let enabled = window.has_image;
    let ink = if enabled { look::INK } else { look::DISABLED };
    let words = text(zoom_words(window))
        .size(TEXT)
        .color(ink)
        .wrapping(Wrapping::None);
    let main = button(
        container(words)
            .align_right(Length::Fill)
            .center_y(Length::Fill),
    )
    .padding(Padding::default().right(4.0))
    .width(ZOOM_WIDTH - ZOOM_ARROW)
    .height(Length::Fill)
    .style(look::flat(false))
    .on_press_maybe(enabled.then_some(Message::ZoomPressed));
    let small = text("\u{25bc}").size(8).color(ink);
    let more = button(container(small).center(Length::Fill))
        .padding(0)
        .width(ZOOM_ARROW)
        .height(Length::Fill)
        .style(look::flat(false))
        .on_press_maybe(enabled.then_some(Message::OpenPopup(Popup::Zoom)));
    tooltip(
        row![main, more].width(ZOOM_WIDTH).height(Length::Fill),
        container(text(ZOOM_TIP).size(TEXT))
            .padding([4, 6])
            .style(look::note),
        tooltip::Position::Top,
    )
    .gap(4)
    .padding(0)
    .delay(std::time::Duration::from_millis(150))
    .into()
}

/// A progress bar `width` px wide, filled up to `fraction`.
fn progress<'a>(fraction: f32, width: f32) -> Element<'a, Message> {
    let done = (width - 2.0) * fraction.clamp(0.0, 1.0);
    let filled = container(Space::new())
        .width(done)
        .height(Length::Fill)
        .style(look::ground(look::ACCENT));
    container(filled)
        .padding(1)
        .width(width)
        .height(14)
        .style(look::framed(look::BUTTON, look::BUTTON_EDGE, 0.0))
        .into()
}

/// The status bar.
pub fn status(window: &MainWindow) -> Element<'_, Message> {
    let mut line = row![]
        .spacing(8)
        .height(Length::Fill)
        .align_y(Alignment::Center);
    if window.scanner_stuck {
        line = line.push(stuck());
    }
    // a long message (a saved file's path) is cut, the boxes on the right keep their place
    let said = text(&window.status_text)
        .size(TEXT)
        .wrapping(Wrapping::None);
    line = line
        .push(container(said).width(Length::Fill).clip(true))
        .push(zoom_button(window))
        .push(widgets::weak(&window.size_text).wrapping(Wrapping::None));
    if window.progress_visible {
        line = line.push(progress(window.progress_fraction, PROGRESS));
    }
    container(line)
        .padding(Padding::from([1.0, 4.0]))
        .width(Length::Fill)
        .height(STATUS)
        .style(look::framed(look::PANEL, look::BUTTON_EDGE, 0.0))
        .into()
}

/// The window over everything while the sheets go to the printer (PDF Touch+'s own).
pub fn printing(window: &MainWindow) -> Element<'_, Message> {
    let percent = (window.progress_fraction.clamp(0.0, 1.0) * 100.0).round();
    let inside = column![
        widgets::bold("Print"),
        widgets::words("Printing\u{2026}"),
        progress(window.progress_fraction, PRINTING - 24.0),
        row![
            widgets::words(format!("{percent}%")).width(Length::Fill),
            widgets::push("Cancel", None, true, false, Message::PrintStop),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .padding(12);
    widgets::modal(window, PRINTING, inside)
}

// ------------------------------------------------------------------ the pop-up menus

/// How a menu's lines look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    /// An icon column, the words, the shortcut.
    Icons,
    /// Resolutions: a tick before the words, bold headers.
    Dpi,
}

/// One line of the open menu.
struct Line<'a> {
    words: String,
    keys: &'a str,
    enabled: bool,
    bold: bool,
    separator: bool,
    icon: Option<&'a Handle>,
}

fn slot_lines(slots: &[MenuSlot]) -> Vec<Line<'_>> {
    slots
        .iter()
        .map(|slot| {
            let (words, keys) = slot.title.split_once('\t').unwrap_or((&slot.title, ""));
            Line {
                words: words.to_owned(),
                keys,
                enabled: slot.enabled,
                bold: false,
                separator: slot.separator,
                icon: slot.icon.as_ref(),
            }
        })
        .collect()
}

fn dpi_lines<'a>(slots: &[DpiSlot]) -> Vec<Line<'a>> {
    slots
        .iter()
        .map(|slot| {
            let tick = if slot.checked { "\u{2713} " } else { "    " };
            Line {
                words: format!("{tick}{}", slot.title),
                keys: "",
                enabled: slot.enabled,
                bold: slot.bold,
                separator: false,
                icon: None,
            }
        })
        .collect()
}

/// The lines of the menu `popup`.
fn lines_of(window: &MainWindow, popup: Popup) -> (Look, Vec<Line<'_>>) {
    match popup {
        Popup::Bar(at) => {
            let items = window.menus.get(at).map(|menu| menu.items.as_slice());
            (Look::Icons, slot_lines(items.unwrap_or_default()))
        }
        Popup::Card(at) => {
            let items = if window.cards.get(at).is_some_and(|card| card.mother) {
                &window.mother_menu_items
            } else {
                &window.card_menu_items
            };
            (Look::Icons, slot_lines(items))
        }
        Popup::Tool => (Look::Icons, slot_lines(&window.rust_menu_items)),
        Popup::Add(_) => (Look::Dpi, dpi_lines(&window.add_dpi_items)),
        Popup::Prescan => (Look::Dpi, dpi_lines(&window.prescan_menu_items)),
        Popup::Zoom => {
            let lines = ZOOMS.iter().map(|&(words, _)| Line {
                words: words.to_owned(),
                keys: "",
                enabled: true,
                bold: false,
                separator: false,
                icon: None,
            });
            (Look::Icons, lines.collect())
        }
    }
}

fn line_height(look: Look, line: &Line<'_>) -> f32 {
    match look {
        _ if line.separator => DIVIDER,
        Look::Icons => ROW,
        Look::Dpi => DPI_ROW,
    }
}

fn words_width(words: &str, bold: bool) -> f32 {
    words.chars().count() as f32 * if bold { BOLD_LETTER } else { LETTER }
}

/// The widest of the words and the widest of the shortcuts.
fn columns(lines: &[Line<'_>]) -> (f32, f32) {
    let widest = |all: (f32, f32), line: &Line<'_>| {
        (
            all.0.max(words_width(&line.words, line.bold)),
            all.1.max(words_width(line.keys, false)),
        )
    };
    lines.iter().fold((0.0, 0.0), widest)
}

/// The size of a menu with these lines.
fn size_of(look: Look, lines: &[Line<'_>]) -> (f32, f32) {
    let (words, keys) = columns(lines);
    let width = match look {
        // icon column, words, the gap and the shortcuts, the right edge
        Look::Icons => {
            let keys = if keys > 0.0 { 24.0 + keys } else { 0.0 };
            (28.0 + words + keys + 20.0).max(NARROWEST)
        }
        Look::Dpi => words + 24.0,
    };
    let height: f32 = lines.iter().map(|line| line_height(look, line)).sum();
    (width.ceil() + 2.0 * PAD, height + 2.0 * PAD)
}

/// Where a menu of `size` goes and how high it may be, kept inside a window of `window`'s
/// size. `at` is its top left corner; for `Prescan` and `Zoom` its bottom left one.
fn place(popup: Popup, size: (f32, f32), at: (f32, f32), window: (f32, f32)) -> (f32, f32, f32) {
    let (x, y) = at;
    let room = match popup {
        Popup::Bar(_) => window.1 - MENU_BAR - MARGIN,
        _ => window.1 - 2.0 * MARGIN,
    };
    let height = size.1.min(room.max(0.0));
    let left = x.min(window.0 - size.0 - MARGIN).max(0.0);
    let top = match popup {
        Popup::Bar(_) => MENU_BAR,
        Popup::Prescan | Popup::Zoom => (y - height).max(0.0),
        _ => y.min(window.1 - height - MARGIN).max(0.0),
    };
    (left, top, height)
}

/// One line of a menu.
fn line_view<'a>(look: Look, at: usize, line: Line<'a>, keys: f32) -> Element<'a, Message> {
    let height = line_height(look, &line);
    if line.separator {
        let rule = container(Space::new())
            .width(Length::Fill)
            .height(1)
            .style(look::ground(look::SEPARATOR));
        let gap = container(rule)
            .padding([0, 4])
            .width(Length::Fill)
            .center_y(height);
        return mouse_area(gap).on_enter(Message::PopupHovered(None)).into();
    }
    let font = if line.bold { look::BOLD } else { look::FONT };
    let mut words = text(line.words)
        .size(TEXT)
        .font(font)
        .wrapping(Wrapping::None)
        .width(Length::Fill);
    if look == Look::Dpi && !line.enabled {
        words = words.color(look::WEAK);
    }
    let mut face = row![].align_y(Alignment::Center).height(Length::Fill);
    if look == Look::Icons {
        face = face
            .push(widgets::icon(line.icon, 16.0, line.enabled))
            .push(Space::new().width(8));
    }
    face = face.push(words);
    if keys > 0.0 {
        let keys_text = text(line.keys)
            .size(TEXT)
            .wrapping(Wrapping::None)
            .width(keys)
            .align_x(Alignment::End);
        face = face.push(keys_text);
    }
    let right = if look == Look::Icons { 12.0 } else { 4.0 };
    let entry = button(face)
        .padding(Padding::default().left(4.0).right(right))
        .width(Length::Fill)
        .height(height)
        .style(look::line)
        .on_press_maybe(line.enabled.then_some(Message::PopupPicked(at)));
    // a line that cannot be chosen counts as none for the preview
    mouse_area(entry)
        .on_enter(Message::PopupHovered(line.enabled.then_some(at)))
        .into()
}

/// The open pop-up menu, over everything.
pub fn layer(window: &MainWindow) -> Option<Element<'_, Message>> {
    let popup = window.popup?;
    let (look, lines) = lines_of(window, popup);
    let size = size_of(look, &lines);
    let at = match popup {
        Popup::Bar(at) => (title_left(window, at), MENU_BAR),
        _ => window.popup_at,
    };
    let (left, top, height) = place(popup, size, at, (window.width, window.height));
    let keys = columns(&lines).1;
    let rows = lines
        .into_iter()
        .enumerate()
        .map(|(at, line)| line_view(look, at, line, keys));
    let list = container(column(rows)).padding(PAD).width(Length::Fill);
    let list: Element<'_, Message> = if height < size.1 {
        scrollable(list).height(Length::Fill).into()
    } else {
        list.into()
    };
    let framed = container(list)
        .width(size.0)
        .height(height)
        .style(|theme| container::Style {
            background: Some(look::PANEL.into()),
            ..look::floating(theme)
        });
    // a press on the menu itself does not close it
    let menu = mouse_area(framed)
        .on_press(Message::Nothing)
        .on_right_press(Message::Nothing)
        .on_exit(Message::PopupHovered(None))
        .interaction(mouse::Interaction::Idle);
    let outside = mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
        .on_press(Message::ClosePopup)
        .on_right_press(Message::ClosePopup)
        .on_scroll(|_| Message::Nothing)
        .interaction(mouse::Interaction::Idle);
    // the titles of the menu bar still get the mouse: moving along them switches the menu
    let outside: Element<'_, Message> = if matches!(popup, Popup::Bar(_)) {
        column![Space::new().height(MENU_BAR), outside].into()
    } else {
        outside.into()
    };
    let placed = container(menu)
        .padding(Padding::default().left(left).top(top))
        .width(Length::Fill)
        .height(Length::Fill);
    Some(stack![outside, placed].into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::headless::{app, shoot, tell};

    const WINDOW: (f32, f32) = (1000.0, 600.0);

    #[test]
    fn a_menu_stays_inside_the_window() {
        let size = (200.0, 100.0);
        let card = Popup::Card(0);
        assert_eq!(place(card, size, (50.0, 60.0), WINDOW), (50.0, 60.0, 100.0));
        assert_eq!(
            place(card, size, (990.0, 590.0), WINDOW),
            (796.0, 496.0, 100.0)
        );
    }

    #[test]
    fn prescan_and_zoom_go_up_and_bar_menus_go_under_the_bar() {
        let size = (200.0, 100.0);
        assert_eq!(
            place(Popup::Zoom, size, (50.0, 576.0), WINDOW),
            (50.0, 476.0, 100.0)
        );
        assert_eq!(
            place(Popup::Bar(1), size, (40.0, 0.0), WINDOW),
            (40.0, MENU_BAR, 100.0)
        );
    }

    #[test]
    fn a_menu_higher_than_the_window_is_cut_to_it() {
        let (_, top, height) = place(Popup::Tool, (200.0, 900.0), (0.0, 300.0), WINDOW);
        assert_eq!((top, height), (MARGIN, 592.0));
    }

    #[test]
    fn the_size_follows_the_lines() {
        let slots = [
            MenuSlot {
                title: "Save\tCtrl+S".into(),
                ..MenuSlot::default()
            },
            MenuSlot {
                separator: true,
                ..MenuSlot::default()
            },
        ];
        let (width, height) = size_of(Look::Icons, &slot_lines(&slots));
        assert_eq!(height, ROW + DIVIDER + 2.0 * PAD);
        assert!(width >= NARROWEST);
    }

    #[test]
    fn pictures_of_the_menu_bar() {
        let mut app = app(true);
        for at in 0..app.window.menus.len() {
            app.window.popup = None;
            tell(&mut app, [Message::BarPressed(at)]);
            shoot(&mut app, &format!("bar_{at}"));
        }
    }

    #[test]
    fn pictures_of_the_other_menus() {
        let mut app = app(true);
        tell(&mut app, [Message::CropPlus]);
        let scan = app
            .window
            .cards
            .iter()
            .position(|c| !c.mother && !c.separator)
            .expect("a scan's card");
        let show = |app: &mut crate::app::App, popup, at, name| {
            tell(app, [Message::OpenPopup(popup)]);
            app.window.popup_at = at;
            shoot(app, name);
        };
        show(&mut app, Popup::Card(0), (900.0, 100.0), "card_mother");
        show(&mut app, Popup::Card(scan), (900.0, 300.0), "card_scan");
        show(&mut app, Popup::Card(0), (1295.0, 815.0), "card_corner");
        show(&mut app, Popup::Add(0), (900.0, 200.0), "add");
        for (popup, name) in [(Popup::Prescan, "prescan"), (Popup::Zoom, "zoom")] {
            tell(&mut app, [Message::OpenPopup(popup)]);
            shoot(&mut app, name);
        }
        for (action, name) in [
            (Action::MeasureTool, "tool_measure"),
            (Action::StraightenTool, "tool_straighten"),
        ] {
            tell(&mut app, [Message::ToolMenu(action)]);
            shoot(&mut app, name);
        }
        app.window.height = 200.0;
        tell(&mut app, [Message::BarPressed(2)]);
        shoot(&mut app, "low_window");
        app.window.popup = None;
        app.window.height = 300.0;
        tell(&mut app, [Message::OpenPopup(Popup::Prescan)]);
        shoot(&mut app, "scrolled");
    }

    #[test]
    fn pictures_of_the_status_bar() {
        let mut empty = app(false);
        shoot(&mut empty, "status_empty");
        let mut app = app(true);
        app.window.scanner_stuck = true;
        app.window.progress_visible = true;
        app.window.progress_fraction = 0.4;
        app.window.status_text = "A very long message about a saved file. ".repeat(8);
        shoot(&mut app, "status_busy");
        app.window.width = 900.0;
        shoot(&mut app, "status_narrow");
        app.window.printing = true;
        shoot(&mut app, "printing");
    }
}
