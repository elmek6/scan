//! The controls every page of the window is made of, as tight as Windows' own
//! (`docs/kompakt-olcu.md`): boxes 26 px high, buttons 28 px, text 14 px.

use iced::widget::image::Handle;
use iced::widget::{
    Column, Space, TextInput, button, checkbox, column, container, image, mouse_area, pick_list,
    radio, row, slider, stack, text, text_input, tooltip,
};
use iced::{Alignment, Color, Element, Length, Padding, mouse};

use crate::escape::Closable;
use crate::look::{self, TEXT};
use crate::window::{MainWindow, Message, SpinId};

/// The height of a box.
pub const FIELD: f32 = 26.0;
/// The height of a push button.
pub const BUTTON: f32 = 28.0;
/// The side of a toolbar button without label or arrow.
pub const TOOL: f32 = 30.0;
/// The width the arrow adds to a toolbar button.
pub const TOOL_ARROW: f32 = 14.0;
/// The width of a toolbar's dividing line.
pub const TOOL_LINE: f32 = 9.0;

/// The height of a line of text: whole pixels, so that what stands under it is not blurred.
const LINE: text::LineHeight = text::LineHeight::Absolute(iced::Pixels(19.0));

/// Between a box's edge and its text: 3 + 19 + 4 make its 26 px.
const BOX_PADDING: Padding = Padding {
    top: 3.0,
    right: 5.0,
    bottom: 4.0,
    left: 5.0,
};

/// How a note waits before it shows (ScanIt's own 150 ms).
const TIP_DELAY: std::time::Duration = std::time::Duration::from_millis(150);

/// Ordinary text.
pub fn words<'a>(what: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(what).size(TEXT).line_height(LINE).color(look::INK)
}

/// A side note.
pub fn weak<'a>(what: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(what).size(TEXT).line_height(LINE).color(look::WEAK)
}

/// Bold text.
pub fn bold<'a>(what: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    words(what).font(look::BOLD)
}

/// An icon; greyed when it cannot be used.
pub fn icon<'a>(handle: Option<&Handle>, side: f32, enabled: bool) -> Element<'a, Message> {
    match handle {
        Some(handle) => image(handle.clone())
            .width(side)
            .height(side)
            .opacity(if enabled { 1.0 } else { 0.35_f32 })
            .into(),
        None => Space::new().width(side).height(side).into(),
    }
}

/// `content` with a note under it once the mouse rests on it.
pub fn with_tip<'a>(
    content: impl Into<Element<'a, Message>>,
    tip: impl text::IntoFragment<'a>,
) -> Element<'a, Message> {
    let tip = tip.into_fragment();
    if tip.is_empty() {
        return content.into();
    }
    tooltip(
        content,
        container(text(tip).size(TEXT).line_height(LINE))
            .padding([4, 6])
            .style(look::note),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .padding(0)
    .delay(TIP_DELAY)
    .into()
}

/// The small arrow that opens a list.
fn arrow<'a>(up: bool, enabled: bool) -> Element<'a, Message> {
    text(if up { "\u{25b2}" } else { "\u{25bc}" })
        .size(8)
        .color(if enabled { look::WEAK } else { look::DISABLED })
        .into()
}

/// A flat toolbar button: icon, bold label (may be empty), note, and the arrow of its own menu.
pub fn tool_button<'a>(
    handle: Option<&Handle>,
    label: &'a str,
    tip: &'a str,
    enabled: bool,
    on: bool,
    press: Message,
    menu: Option<Message>,
) -> Element<'a, Message> {
    let mut face = row![icon(handle, 24.0, enabled)]
        .spacing(4)
        .align_y(Alignment::Center);
    if !label.is_empty() {
        face = face.push(text(label).size(TEXT).line_height(LINE).font(look::BOLD));
    }
    if let Some(open) = menu {
        let small = button(container(arrow(false, enabled)).center(Length::Fill))
            .padding(0)
            .width(TOOL_ARROW - 4.0)
            .height(Length::Fill)
            .style(look::flat(false))
            .on_press_maybe(enabled.then_some(open));
        face = face.push(small);
    }
    let face = button(face)
        .padding(3)
        .height(TOOL)
        .style(look::flat(on))
        .on_press_maybe(enabled.then_some(press));
    with_tip(face, tip)
}

/// A dividing line of a toolbar.
pub fn tool_line<'a>() -> Element<'a, Message> {
    container(
        container(Space::new())
            .width(1)
            .height(20)
            .style(look::ground(look::SEPARATOR)),
    )
    .center_x(TOOL_LINE)
    .center_y(TOOL)
    .into()
}

/// A small flat button that is only an icon.
pub fn icon_button<'a>(
    handle: Option<&Handle>,
    side: f32,
    tip: &'a str,
    enabled: bool,
    press: Message,
) -> Element<'a, Message> {
    let face = button(icon(handle, side, enabled))
        .padding(3)
        .style(look::flat(false))
        .on_press_maybe(enabled.then_some(press));
    with_tip(face, tip)
}

/// A push button, at least 88 px wide.
pub fn push<'a>(
    label: &'a str,
    handle: Option<&Handle>,
    enabled: bool,
    primary: bool,
    press: Message,
) -> Element<'a, Message> {
    let mut face = row![].spacing(5).align_y(Alignment::Center);
    if handle.is_some() {
        face = face.push(icon(handle, 16.0, enabled));
    }
    face = face.push(
        text(label)
            .size(TEXT)
            .line_height(LINE)
            .wrapping(text::Wrapping::None),
    );
    // enough to know whether 88 px is too little
    let wide =
        label.chars().count() as f32 * look::LETTER + if handle.is_some() { 21.0 } else { 0.0 };
    button(
        container(face)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .padding(0)
    .width((wide + 20.0).max(88.0))
    .height(BUTTON)
    .style(look::push(primary))
    .on_press_maybe(enabled.then_some(press))
    .into()
}

/// A check box.
pub fn check<'a>(
    label: &'a str,
    checked: bool,
    enabled: bool,
    tick: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    checkbox(checked)
        .label(label)
        .size(14)
        .spacing(6)
        .text_size(TEXT)
        .text_line_height(LINE)
        .style(look::check)
        .on_toggle_maybe(enabled.then_some(tick))
        .into()
}

/// One of a few round choices.
pub fn choice<'a>(label: &'a str, checked: bool, press: Message) -> Element<'a, Message> {
    radio(label, (), checked.then_some(()), move |()| press.clone())
        .size(14)
        .spacing(6)
        .text_size(TEXT)
        .text_line_height(LINE)
        .style(look::round)
        .into()
}

/// An entry of a drop-down list: told apart by its place, as two may have the same words.
#[derive(Debug, Clone)]
struct Entry {
    at: usize,
    words: String,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
    }
}

impl std::fmt::Display for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.words)
    }
}

/// A drop-down list.
pub fn combo<'a>(
    items: &[String],
    index: usize,
    width: impl Into<Length>,
    enabled: bool,
    choose: impl Fn(usize) -> Message + 'a,
) -> Element<'a, Message> {
    let width = width.into();
    if !enabled {
        let shown = items.get(index).cloned().unwrap_or_default();
        let face = row![
            text(shown)
                .size(TEXT)
                .line_height(LINE)
                .color(look::DISABLED)
                .wrapping(text::Wrapping::None)
                .width(Length::Fill),
            arrow(false, false)
        ]
        .align_y(Alignment::Center);
        return container(face)
            .padding([0, 5])
            .width(width)
            .center_y(FIELD)
            .clip(true)
            .style(look::framed(look::WINDOW, look::BUTTON_EDGE, 0.0))
            .into();
    }
    // a long name stays on one line (unbreakable spaces) and is cut under the arrow
    let entries: Vec<Entry> = items
        .iter()
        .enumerate()
        .map(|(at, words)| Entry {
            at,
            words: words.replace(' ', "\u{a0}"),
        })
        .collect();
    let chosen = entries.get(index).cloned();
    let list = pick_list(entries, chosen, move |entry| choose(entry.at))
        .width(Length::Fill)
        .padding(BOX_PADDING)
        .text_size(TEXT)
        .text_line_height(LINE)
        .handle(pick_list::Handle::None)
        .style(look::combo)
        .menu_style(look::combo_menu);
    let patch = container(arrow(false, true))
        .center_x(17)
        .center_y(FIELD - 2.0)
        .style(look::ground(look::PANEL));
    container(stack![
        Element::new(Closable(list.into())),
        container(patch).align_right(Length::Fill).padding(1)
    ])
    .width(width)
    .clip(true)
    .into()
}

/// A one-line box to type in; add `.on_submit` or `.id` to it where needed.
pub fn edit<'a>(
    value: &str,
    width: impl Into<Length>,
    enabled: bool,
    typed: impl Fn(String) -> Message + 'a,
) -> TextInput<'a, Message> {
    text_input("", value)
        .width(width)
        .padding(BOX_PADDING)
        .size(TEXT)
        .line_height(LINE)
        .style(look::input)
        .on_input_maybe(enabled.then_some(typed))
}

/// A whole-number box with its two small arrows.
pub fn spin<'a>(
    window: &MainWindow,
    id: SpinId,
    width: f32,
    enabled: bool,
) -> Element<'a, Message> {
    let value = id.value(window);
    let shown = match &window.typing {
        Some((typing, so_far)) if *typing == id => so_far.clone(),
        _ => value.to_string(),
    };
    let typed = edit(&shown, width, enabled, move |typed| {
        Message::SpinTyped(id, typed)
    });
    with_arrows(typed, width, enabled, |by| Message::SpinStep(id, by))
}

/// `typed`, `width` px wide, with two small arrows inside it at its right edge; `step` is told
/// 1 (up) or -1 (down).
pub fn with_arrows<'a>(
    typed: TextInput<'a, Message>,
    width: f32,
    enabled: bool,
    step: impl Fn(i32) -> Message,
) -> Element<'a, Message> {
    let step = |up: bool| {
        button(container(arrow(up, enabled)).center(Length::Fill))
            .padding(0)
            .width(15)
            .height(FIELD / 2.0 - 1.0)
            .style(look::flat(false))
            .on_press_maybe(enabled.then(|| step(if up { 1 } else { -1 })))
    };
    stack![
        typed,
        container(column![step(true), step(false)])
            .align_right(width)
            .padding(1)
    ]
    .into()
}

/// A slider of whole numbers.
pub fn slide<'a>(
    range: std::ops::RangeInclusive<i32>,
    value: i32,
    moved: impl Fn(i32) -> Message + 'a,
) -> Element<'a, Message> {
    slider(range, value, moved)
        .width(Length::Fill)
        .height(18)
        .style(look::slide)
        .into()
}

/// A titled frame around a group of controls.
pub fn group<'a>(title: &'a str, inside: Column<'a, Message>) -> Element<'a, Message> {
    container(
        column![
            container(words(title)).center_y(25),
            inside.spacing(4).width(Length::Fill)
        ]
        .width(Length::Fill),
    )
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 7.0,
        left: 8.0,
    })
    .width(Length::Fill)
    .style(look::framed(Color::TRANSPARENT, look::SEPARATOR, 3.0))
    .into()
}

/// A label of a fixed width before a box.
pub fn label<'a>(what: &'a str, width: f32) -> Element<'a, Message> {
    words(what).width(width).into()
}

/// A window `width` px wide laid over the main one, which is dimmed and takes no clicks.
pub fn modal<'a>(
    window: &MainWindow,
    width: f32,
    inside: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let framed = container(inside)
        .width(width.min(window.width - 8.0))
        .max_height(window.height - 8.0)
        .style(look::floating);
    // a press inside must not reach the page below either
    let framed = mouse_area(framed).on_press(Message::Nothing);
    mouse_area(
        container(framed)
            .center(Length::Fill)
            .style(look::ground(Color::from_rgba8(0, 0, 0, 0.25))),
    )
    .on_press(Message::Nothing)
    .interaction(mouse::Interaction::Idle)
    .into()
}
