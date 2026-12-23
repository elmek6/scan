//! The session panel at the right: the group list, the cards and the Save / Print row.

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    Stack, column, container, float, image, mouse_area, row, scrollable, space, stack, text,
};
use iced::{Alignment, Color, ContentFit, Element, Length, Padding, Shadow, Vector, mouse};

use crate::app::CARDS_ID;
use crate::icons::icon;
use crate::look::{self, TEXT};
use crate::widgets::{check, combo, icon_button, tool_button, tool_line, with_tip};
use crate::window::{CardItem, Drag, MainWindow, Message, Popup, ToolItem};

/// The side of a group's own picture.
const MOTHER_THUMB: f32 = 150.0;
/// The side of a scan's picture. A scan card is this plus [`BELOW`] high; with [`GAP`] the
/// cards stand 188 px apart, which dropping a dragged card counts on.
const SCAN_THUMB: f32 = 130.0;
/// How much wider than its picture a card is.
const BESIDE: f32 = 24.0;
/// How much higher than its picture a card is.
const BELOW: f32 = 50.0;
/// The space between two lines of the list.
const GAP: f32 = 8.0;
/// Where the picture starts in its card.
const TOP: f32 = 6.0;
/// The edge of a mother that is not selected.
const MOTHER_EDGE: Color = Color::from_rgb8(0x7f, 0xa6, 0xcf);
/// The edge of a scan that is not selected.
const SCAN_EDGE: Color = Color::from_rgb8(0xb8, 0xb8, 0xb8);

/// Draws it.
pub fn view(window: &MainWindow) -> Element<'_, Message> {
    let group = combo(
        &window.group_items,
        window.group_index,
        Length::Fill,
        window.group_enabled,
        Message::Group,
    );
    let top = row![group, tools(&window.panel_tools, 1.0)]
        .spacing(2)
        .align_y(Alignment::Center);
    let lines = window
        .cards
        .iter()
        .enumerate()
        .map(|(index, item)| line(window, index, item));
    let list = scrollable(column(lines).spacing(GAP).padding(4).width(Length::Fill))
        .id(CARDS_ID)
        .on_scroll(|view| Message::CardsScrolled(view.absolute_offset().y))
        .width(Length::Fill)
        .height(Length::Fill);
    let list = container(list)
        .padding(1)
        .height(Length::Fill)
        .style(look::framed(look::PANEL, look::BUTTON_EDGE, 0.0));
    container(column![top, list, tools(&window.bottom_tools, 4.0)].spacing(4))
        .padding(4)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(look::ground(look::WINDOW))
        .into()
}

/// A row of toolbar buttons.
fn tools(items: &[ToolItem], spacing: f32) -> Element<'_, Message> {
    row(items.iter().map(|item| match item.action {
        Some(action) => tool_button(
            item.icon.as_ref(),
            "",
            &item.tip,
            item.enabled,
            item.on,
            Message::Command(action),
            item.menu.then_some(Message::ToolMenu(action)),
        ),
        None => tool_line(),
    }))
    .spacing(spacing)
    .padding(2)
    .into()
}

/// One line of the list: the line between two groups, or a card.
fn line<'a>(window: &'a MainWindow, index: usize, item: &'a CardItem) -> Element<'a, Message> {
    if item.separator {
        let bar = container(space())
            .width(Length::Fill)
            .height(2)
            .style(look::ground(look::SEPARATOR));
        return container(bar).padding([0, 4]).height(2).into();
    }
    let shift = match window.drag {
        Some(Drag::Card {
            index: dragged,
            moved: true,
            ..
        }) if dragged == index => Some(window.card_shift),
        _ => None,
    };
    let by = shift.unwrap_or(0.0);
    let card = float(card(window, index, item, shift.is_some()))
        .translate(move |_, _| Vector::new(0.0, by));
    container(card).center_x(Length::Fill).into()
}

/// A framed picture with its name, and the small controls on it.
fn card<'a>(
    window: &'a MainWindow,
    index: usize,
    item: &'a CardItem,
    dragged: bool,
) -> Element<'a, Message> {
    let thumb = if item.mother {
        MOTHER_THUMB
    } else {
        SCAN_THUMB
    };
    let (wide, high) = (thumb + BESIDE, thumb + BELOW);
    let free = !window.cards_locked;
    let pointer = match (free, dragged) {
        (false, _) => mouse::Interaction::Idle,
        (true, true) => mouse::Interaction::Grabbing,
        (true, false) => mouse::Interaction::Pointer,
    };
    let face = mouse_area(face(item, thumb, dragged))
        .on_press(Message::CardPressed(index))
        .on_right_press(Message::OpenPopup(Popup::Card(index)))
        .interaction(pointer);
    let tip = if dragged { "" } else { item.tip.as_str() };

    // the buttons lie over the card: they take the press before the card does
    let at = |content: Element<'a, Message>, x: Horizontal, y: Vertical, pad: Padding| {
        container(content)
            .width(wide)
            .height(high)
            .align_x(x)
            .align_y(y)
            .padding(pad)
    };
    // the lower buttons end 1 px below the picture
    let lower = Padding::ZERO.bottom(high - TOP - thumb - 1.0);
    let tick = check("", item.ticked, true, move |on| {
        Message::CardTicked(index, on)
    });
    let cross = icon_button(
        icon("cross").as_ref(),
        16.0,
        if item.mother {
            "Remove this group and its scans"
        } else {
            "Remove this scan"
        },
        free,
        Message::CardRemove(index),
    );
    let menu = icon_button(
        icon("menu").as_ref(),
        16.0,
        if item.mother {
            "The whole bed alone: Copy, Save, Print"
        } else {
            "This scan alone: Copy, Save, Print"
        },
        free,
        Message::OpenPopup(Popup::Card(index)),
    );
    let mut all: Stack<'a, Message> = stack![
        with_tip(face, tip),
        at(
            tick,
            Horizontal::Left,
            Vertical::Top,
            Padding::ZERO.left(4).top(5)
        ),
        at(
            cross,
            Horizontal::Right,
            Vertical::Top,
            Padding::ZERO.right(3).top(3)
        ),
        at(menu, Horizontal::Right, Vertical::Bottom, lower.right(3)),
    ];
    if item.mother {
        let (name, tip) = if item.full {
            (
                "add",
                "Add the crop box to this group (cut out of the full scan)",
            )
        } else {
            (
                "image_add",
                "Scan the crop box again and add it to this group: choose the resolution",
            )
        };
        let add = icon_button(
            icon(name).as_ref(),
            20.0,
            tip,
            window.cards_adding && free,
            Message::CardAdd(index),
        );
        all = all.push(at(add, Horizontal::Left, Vertical::Bottom, lower.left(3)));
    }
    all.width(wide).height(high).into()
}

/// The card without its buttons: frame, picture and name.
fn face(item: &CardItem, thumb: f32, dragged: bool) -> Element<'_, Message> {
    let picture: Element<'_, Message> = match &item.picture {
        Some(handle) => image(handle.clone())
            .width(thumb)
            .height(thumb)
            .content_fit(ContentFit::Contain)
            .into(),
        None => space().width(thumb).height(thumb).into(),
    };
    let font = iced::Font {
        style: if item.unsaved {
            iced::font::Style::Italic
        } else {
            iced::font::Style::Normal
        },
        ..if item.mother { look::BOLD } else { look::FONT }
    };
    // one line, centred; what is too long is cut at the frame
    let name = container(
        text(item.name.as_str())
            .size(TEXT)
            .font(font)
            .wrapping(text::Wrapping::None),
    )
    .center_x(thumb + BESIDE - 8.0)
    .height(36)
    .clip(true);
    let inside = column![picture, name].spacing(4).align_x(Alignment::Center);
    let back = if item.mother {
        look::MOTHER
    } else {
        look::WINDOW
    };
    let (edge, thick) = match (item.selected, item.mother) {
        (true, _) => (look::ACCENT, 2.0),
        (false, true) => (MOTHER_EDGE, 1.0),
        (false, false) => (SCAN_EDGE, 1.0),
    };
    container(inside)
        .width(thumb + BESIDE)
        .height(thumb + BELOW)
        .center_x(thumb + BESIDE)
        .padding(Padding::ZERO.top(TOP))
        .style(move |theme| {
            let mut style = look::framed(back, edge, 4.0)(theme);
            style.border.width = thick;
            if dragged {
                style.shadow = Shadow {
                    color: Color::from_rgba8(0, 0, 0, 0.38),
                    offset: Vector::ZERO,
                    blur_radius: 6.0,
                };
            }
            style
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless::{app, shoot, tell};

    #[test]
    fn pictures_of_the_cards() {
        shoot(&mut app(false), "cards_empty");

        let mut group = app(true);
        shoot(&mut group, "cards_group");
        tell(&mut group, [Message::CropPlus, Message::CropPlus]);
        group.window.height = 900.0;
        shoot(&mut group, "cards_scans");

        for (width, name) in [(160.0, "cards_160"), (400.0, "cards_400")] {
            group.window.right_width = width;
            shoot(&mut group, name);
        }

        group.window.right_width = 210.0;
        if let Some(card) = group.window.cards.get_mut(2) {
            card.name = "a picture with a very long file name, added from disk".to_owned();
        }
        group.window.drag = Some(Drag::Card {
            index: 1,
            from: 0.0,
            moved: true,
        });
        group.window.card_shift = 60.0;
        shoot(&mut group, "cards_dragged");
    }
}
