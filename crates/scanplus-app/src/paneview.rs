//! The middle view: the toolbar, the picture, the crop box, the coordinate rulers.
//!
//! The scan view is a stack of layers of one size (pictures draw over the lines of their own
//! layer): the picture, the crop box and the rulers' labels, the ruler bands, then the + button.
//! The ruler canvas is the one that listens to the mouse.

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::image::Renderer as _;
use iced::advanced::text::{self as core_text, Paragraph as _};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Layout, Renderer as _, layout, renderer};
use iced::alignment::Vertical;
use iced::time::Instant;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{Space, button, column, container, mouse_area, pin, row, sensor, stack, text};
use iced::{
    Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme, Vector, mouse,
};

use crate::app::pane_size;
use crate::cropbox::Pointer;
use crate::events::PANE_MARGIN;
use crate::look::{self, TEXT};
use crate::pane::{Axis, BAND, BAR, tick_length};
use crate::widgets;
use crate::window::{Area, MainWindow, Message, MouseButton, PaneEvent, RulerTag};

/// What stands in the view while there is no picture.
const PLACEHOLDER: &str = "Press Prescan to scan the whole bed, then draw the crop box.";
/// The longest pause between the two presses of a double click.
const DOUBLE_MS: u128 = 400;
/// How far apart the two presses of a double click may be.
const DOUBLE_PX: f32 = 4.0;

/// Draws it.
pub fn view(window: &MainWindow) -> Element<'_, Message> {
    let body = if window.save_visible {
        crate::saveview::save_page(window)
    } else {
        container(
            sensor(scan_view(window))
                .on_show(pane_size)
                .on_resize(pane_size),
        )
        .padding(PANE_MARGIN)
        .into()
    };
    column![
        tool_row(window),
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(look::ground(Color::from_rgb8(0xa0, 0xa0, 0xa0))),
    ]
    .into()
}

fn tool_row(window: &MainWindow) -> Element<'_, Message> {
    let mut tools = row![].spacing(1);
    for item in &window.tools {
        tools = tools.push(match item.action {
            Some(action) => widgets::tool_button(
                item.icon.as_ref(),
                "",
                &item.tip,
                item.enabled,
                item.on,
                Message::Command(action),
                item.menu.then_some(Message::ToolMenu(action)),
            ),
            None => widgets::tool_line(),
        });
    }
    let label = container(widgets::words(&window.view_label).wrapping(text::Wrapping::None))
        .width(Length::Fill)
        .center_y(30)
        .clip(true);
    row![tools, Space::new().width(16), label]
        .padding(Padding {
            top: 2.0,
            right: 0.0,
            bottom: 2.0,
            left: 2.0,
        })
        .height(34)
        .into()
}

fn scan_view(window: &MainWindow) -> Element<'_, Message> {
    let mut layers = stack![
        Element::new(Picture(window)),
        layer(OverlayLayer(window)),
        layer(TopLayer(window)),
    ]
    .width(Length::Fill)
    .height(Length::Fill);
    if let Some(plus) = plus_button(window) {
        layers = layers.push(plus);
    }
    if !window.has_image {
        layers = layers.push(
            container(
                widgets::weak(PLACEHOLDER)
                    .width(Length::Fill)
                    .align_x(iced::Center),
            )
            .padding(8)
            .center_y(Length::Fill),
        );
    }
    container(layers)
        .style(look::ground(look::PANEL))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn layer<'a>(program: impl canvas::Program<Message> + 'a) -> Element<'a, Message> {
    Canvas::new(program)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The part of the view inside the ruler bands.
fn inside(window: &MainWindow, size: Size) -> Rectangle {
    let band = window.pane.band();
    Rectangle {
        x: band,
        y: band,
        width: (size.width - band).max(0.0),
        height: (size.height - band).max(0.0),
    }
}

/// The + in the middle of the crop box, shown while all of it is in the view.
fn plus_button(window: &MainWindow) -> Option<Element<'_, Message>> {
    let area = window.plus_area()?;
    let (band, (w, h)) = (window.pane.band(), window.pane.size);
    if area.x < band || area.y < band || area.x + area.w > w || area.y + area.h > h {
        return None;
    }
    let adding = window.cards_adding;
    let face = button(
        container(widgets::icon(window.crop_add_icon.as_ref(), 32.0, adding)).center(Length::Fill),
    )
    .padding(0)
    .width(area.w)
    .height(area.h)
    .style(move |_: &Theme, status| button::Style {
        background: Some(
            Color {
                a: if adding && matches!(status, button::Status::Hovered | button::Status::Pressed)
                {
                    1.0
                } else {
                    0.78
                },
                ..Color::WHITE
            }
            .into(),
        ),
        border: iced::Border {
            radius: (area.w / 2.0).into(),
            ..iced::Border::default()
        },
        ..button::Style::default()
    })
    .on_press_maybe(adding.then_some(Message::CropPlus));
    let full = window
        .crop_add_card
        .and_then(|at| window.cards.get(at))
        .is_some_and(|card| card.full);
    let tip = if full {
        "Add the crop box to this group (cut out of the full scan)"
    } else {
        "Scan the crop box again and add it to this group: choose the resolution"
    };
    // the button lies over the view: it hands the wheel on
    let (x, y) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    let face = mouse_area(face)
        .on_scroll(move |delta| Message::Pane(PaneEvent::Wheel(notches(delta), x, y)));
    Some(pin(widgets::with_tip(face, tip)).x(area.x).y(area.y).into())
}

// ------------------------------------------------------------------ drawing helpers

fn fill(frame: &mut Frame, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if w > 0.0 && h > 0.0 {
        frame.fill_rectangle(Point::new(x, y), Size::new(w, h), color);
    }
}

fn outline(frame: &mut Frame, area: Area, color: Color) {
    // half a pixel in, so that the line covers whole pixels
    let path = Path::rectangle(
        Point::new(area.x + 0.5, area.y + 0.5),
        Size::new((area.w - 1.0).max(0.0), (area.h - 1.0).max(0.0)),
    );
    frame.stroke(&path, Stroke::default().with_color(color).with_width(1.0));
}

fn write(frame: &mut Frame, words: String, at: Point, size: f32, color: Color, centred: bool) {
    frame.fill_text(canvas::Text {
        content: words,
        position: at,
        color,
        size: size.into(),
        font: look::FONT,
        align_x: if centred {
            core_text::Alignment::Center
        } else {
            core_text::Alignment::Left
        },
        align_y: if centred {
            Vertical::Center
        } else {
            Vertical::Top
        },
        ..canvas::Text::default()
    });
}

fn text_width(words: &str) -> f32 {
    Paragraph::with_text(core_text::Text {
        content: words,
        bounds: Size::INFINITE,
        size: TEXT.into(),
        line_height: core_text::LineHeight::default(),
        font: look::FONT,
        align_x: core_text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: core_text::Shaping::Advanced,
        wrapping: core_text::Wrapping::None,
    })
    .min_width()
}

// ------------------------------------------------------------------ the picture

/// The picture, cut to the part inside the ruler bands. A canvas cannot do this: the renderers
/// cut pictures only at the edge of a drawing layer, so it takes a layer of its own.
struct Picture<'a>(&'a MainWindow);

impl Widget<Message, Theme, Renderer> for Picture<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let window = self.0;
        let (true, Some(picture)) = (window.has_image, &window.view_image) else {
            return;
        };
        let bounds = layout.bounds();
        let at = Vector::new(bounds.x, bounds.y);
        let clip = inside(window, bounds.size()) + at;
        let ((x, y), (w, h)) = (window.pane.origin(), window.pane.drawn());
        let place = Rectangle::new(Point::new(x, y) + at, Size::new(w, h));
        renderer.with_layer(clip, |renderer| {
            renderer.draw_image(picture.into(), place, clip);
        });
    }
}

// ------------------------------------------------------------------ crop box and labels

struct OverlayLayer<'a>(&'a MainWindow);

impl canvas::Program<Message> for OverlayLayer<'_> {
    type State = ();

    fn draw(
        &self,
        (): &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let window = self.0;
        let mut frame = Frame::new(renderer, bounds.size());
        if window.has_image {
            frame.with_clip(inside(window, bounds.size()), |frame| {
                for tag in &window.ruler_tags {
                    ruler_tag(frame, window, tag);
                }
                if window.show_crop {
                    crop_box(frame, window);
                }
            });
        }
        vec![frame.into_geometry()]
    }
}

/// The label of a drawn ruler: the chosen one's always, the others' when the line is long.
fn ruler_tag(frame: &mut Frame, window: &MainWindow, tag: &RulerTag) {
    let ((ox, oy), (w, h)) = (window.pane.origin(), window.pane.drawn());
    let length = ((tag.x2 - tag.x1) * w).hypot((tag.y2 - tag.y1) * h);
    if !tag.chosen && length <= 60.0 {
        return;
    }
    let mid_x = ox + (tag.x1 + tag.x2) / 2.0 * w;
    let mid_y = oy + (tag.y1 + tag.y2) / 2.0 * h;
    let wide = text_width(&tag.text).ceil() + 10.0;
    let back = if tag.chosen {
        look::ACCENT
    } else {
        Color::from_rgb8(0x5a, 0x50, 0x3c)
    };
    fill(frame, mid_x - wide / 2.0, mid_y - 26.0, wide, 18.0, back);
    let middle = Point::new(mid_x, mid_y - 17.0);
    write(frame, tag.text.clone(), middle, TEXT, Color::WHITE, true);
}

/// The bed around the box shaded, a white edge with marching black dashes, square handles.
fn crop_box(frame: &mut Frame, window: &MainWindow) {
    let ((px, py), (pw, ph)) = (window.pane.origin(), window.pane.drawn());
    let b = window.crop_area();
    let shade = Color::from_rgba8(0, 0, 0, 0.353);
    let below = b.y + b.h;
    let right = b.x + b.w;
    fill(frame, px, py, pw, b.y - py, shade);
    fill(frame, px, below, pw, py + ph - below, shade);
    fill(frame, px, b.y, b.x - px, b.h, shade);
    fill(frame, right, b.y, px + pw - right, b.h, shade);

    outline(frame, b, Color::WHITE);
    let ants = f32::from(window.ants);
    for (from, len) in dashes(b.w, ants) {
        fill(frame, b.x + from, b.y, len, 1.0, Color::BLACK);
    }
    for (from, len) in dashes(b.h, b.w + ants) {
        fill(frame, right - 1.0, b.y + from, 1.0, len, Color::BLACK);
    }
    // the bottom and the left edge are walked from their far ends, going round the box
    for (from, len) in dashes(b.w, b.w + b.h + ants) {
        fill(
            frame,
            right - from - len,
            below - 1.0,
            len,
            1.0,
            Color::BLACK,
        );
    }
    for (from, len) in dashes(b.h, 2.0 * b.w + b.h + ants) {
        fill(frame, b.x, below - from - len, 1.0, len, Color::BLACK);
    }

    for (kx, ky) in [
        (0.0, 0.0),
        (0.5, 0.0),
        (1.0, 0.0),
        (0.0, 0.5),
        (1.0, 0.5),
        (0.0, 1.0),
        (0.5, 1.0),
        (1.0, 1.0),
    ] {
        let knob = Area {
            x: (b.x + b.w * kx - 4.0).round(),
            y: (b.y + b.h * ky - 4.0).round(),
            w: 8.0,
            h: 8.0,
        };
        fill(frame, knob.x, knob.y, knob.w, knob.h, Color::WHITE);
        outline(frame, knob, Color::BLACK);
    }
}

/// The dashes (4 px on, 4 px off) of an edge `span` long, as (start, length).
fn dashes(span: f32, shift: f32) -> impl Iterator<Item = (f32, f32)> {
    let shift = shift.rem_euclid(8.0);
    // no edge on a screen is longer than this, however far the view is zoomed
    let count = (span / 8.0).ceil().clamp(0.0, 40_000.0) as u32 + 1;
    (0..count).filter_map(move |k| {
        let t = k as f32 * 8.0 - shift;
        let (from, to) = (t.max(0.0), (t + 4.0).min(span));
        (to > from).then_some((from, to - from))
    })
}

// ------------------------------------------------------------------ rulers and the mouse

struct TopLayer<'a>(&'a MainWindow);

/// What the mouse did so far.
#[derive(Debug, Default)]
struct Held {
    left: bool,
    middle: bool,
    /// When and where the left button last went down (cleared by a double click).
    last: Option<(Instant, f32, f32)>,
}

impl Held {
    fn any(&self) -> bool {
        self.left || self.middle
    }

    fn of(&mut self, button: MouseButton) -> &mut bool {
        match button {
            MouseButton::Left => &mut self.left,
            MouseButton::Middle => &mut self.middle,
        }
    }

    /// The left button went down at `(x, y)`.
    fn press_left(&mut self, now: Instant, x: f32, y: f32) -> PaneEvent {
        if is_double(self.last, now, x, y) {
            self.last = None;
            PaneEvent::Double
        } else {
            self.last = Some((now, x, y));
            PaneEvent::Press(MouseButton::Left, x, y)
        }
    }
}

/// Whether a press at `(x, y)` now is the second one of a double click.
fn is_double(last: Option<(Instant, f32, f32)>, now: Instant, x: f32, y: f32) -> bool {
    last.is_some_and(|(then, lx, ly)| {
        now.duration_since(then).as_millis() <= DOUBLE_MS
            && (x - lx).abs() <= DOUBLE_PX
            && (y - ly).abs() <= DOUBLE_PX
    })
}

/// What a move of the mouse to `at` tells: moves over the view, and, while a button that went
/// down here is held, those outside it too.
fn moved(at: Point, held: bool, over: bool) -> Option<PaneEvent> {
    (held || over).then_some(PaneEvent::Moved(at.x, at.y))
}

fn button_of(button: mouse::Button) -> Option<MouseButton> {
    match button {
        mouse::Button::Left => Some(MouseButton::Left),
        mouse::Button::Middle => Some(MouseButton::Middle),
        _ => None,
    }
}

fn notches(delta: mouse::ScrollDelta) -> f32 {
    match delta {
        mouse::ScrollDelta::Lines { y, .. } => y,
        mouse::ScrollDelta::Pixels { y, .. } => y / 60.0,
    }
}

fn publish(event: PaneEvent) -> canvas::Action<Message> {
    canvas::Action::publish(Message::Pane(event))
}

impl canvas::Program<Message> for TopLayer<'_> {
    type State = Held;

    fn update(
        &self,
        held: &mut Held,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let canvas::Event::Mouse(event) = event else {
            return None;
        };
        let over = cursor.position_over(bounds);
        let local = |p: Point| Point::new(p.x - bounds.x, p.y - bounds.y);
        match *event {
            mouse::Event::ButtonPressed(pressed) => {
                let (pressed, at) = (button_of(pressed)?, local(over?));
                *held.of(pressed) = true;
                let told = match pressed {
                    // two quick presses on a scroll bar are no double click
                    MouseButton::Left if self.0.pane.bar_at(at.x, at.y).is_some() => {
                        held.last = None;
                        PaneEvent::Press(pressed, at.x, at.y)
                    }
                    MouseButton::Left => held.press_left(Instant::now(), at.x, at.y),
                    MouseButton::Middle => PaneEvent::Press(pressed, at.x, at.y),
                };
                Some(publish(told).and_capture())
            }
            mouse::Event::CursorMoved { position } => {
                moved(local(position), held.any(), over.is_some()).map(publish)
            }
            mouse::Event::ButtonReleased(released) => {
                let released = button_of(released)?;
                if !std::mem::take(held.of(released)) {
                    return None;
                }
                // the last known place also when the mouse left the window
                let at = local(cursor.land().position()?);
                Some(publish(PaneEvent::Release(released, at.x, at.y)))
            }
            mouse::Event::WheelScrolled { delta } => {
                let at = local(over?);
                Some(publish(PaneEvent::Wheel(notches(delta), at.x, at.y)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _held: &Held,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let window = self.0;
        let size = bounds.size();
        let mut frame = Frame::new(renderer, size);
        if window.has_image {
            scroll_bars(&mut frame, window, size);
            if window.pane.show_rulers {
                rulers(&mut frame, window, size);
            }
        }
        let whole = Area {
            x: 0.0,
            y: 0.0,
            w: size.width,
            h: size.height,
        };
        outline(&mut frame, whole, Color::from_rgb8(0x70, 0x70, 0x70));
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        held: &Held,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match cursor.position_over(bounds) {
            Some(p) => interaction(self.0, p.x - bounds.x, p.y - bounds.y),
            None if held.any() && self.0.pane.panning() => mouse::Interaction::Grabbing,
            None => mouse::Interaction::None,
        }
    }
}

/// The mouse pointer at `(x, y)` of the view.
fn interaction(window: &MainWindow, x: f32, y: f32) -> mouse::Interaction {
    use mouse::Interaction as I;
    if window.pane.panning() {
        return I::Grabbing;
    }
    if window.has_image && (window.pane.dragging() || window.pane.bar_at(x, y).is_some()) {
        return I::Idle;
    }
    let band = window.pane.band();
    if window.view_hold && window.has_image && x >= band && y >= band {
        return I::Grab;
    }
    if !(window.has_image && window.crop_draggable && window.pane.on_picture(x, y)) {
        return I::Idle;
    }
    match window.crop_pointer {
        Some(Pointer::Cross) => I::Crosshair,
        Some(Pointer::Move) => I::Move,
        Some(Pointer::Horizontal) => I::ResizingHorizontally,
        Some(Pointer::Vertical) => I::ResizingVertically,
        Some(Pointer::Falling) => I::ResizingDiagonallyDown,
        Some(Pointer::Rising) => I::ResizingDiagonallyUp,
        None => I::Idle,
    }
}

/// The scroll bars of a picture bigger than the room.
fn scroll_bars(frame: &mut Frame, window: &MainWindow, size: Size) {
    let band = window.pane.band();
    let track = Color::from_rgba8(0xf0, 0xf0, 0xf0, 0.85);
    let handle = Color::from_rgb8(0x8a, 0x8a, 0x8a);
    if let Some(bar) = window.pane.bar(Axis::Down) {
        let x = size.width - BAR;
        fill(frame, x, band, BAR, bar.track, track);
        let from = band + bar.from;
        fill(frame, x + 1.0, from, BAR - 2.0, bar.handle, handle);
    }
    if let Some(bar) = window.pane.bar(Axis::Across) {
        let y = size.height - BAR;
        fill(frame, band, y, bar.track, BAR, track);
        let from = band + bar.from;
        fill(frame, from, y + 1.0, bar.handle, BAR - 2.0, handle);
    }
}

/// The two ruler bands and their corner: ticks in mm, numbers in cm.
fn rulers(frame: &mut Frame, window: &MainWindow, size: Size) {
    let pane = &window.pane;
    let steps = pane.ruler_steps();
    let ((ox, oy), (kx, ky)) = (pane.origin(), pane.px_per_mm());
    let marks = |mm: f32| (0..=mm.max(0.0) as i32).step_by(steps.0.max(1) as usize);
    let labelled = |mm: i32| mm % steps.1.max(1) == 0;

    let top = Rectangle::new(
        Point::new(BAND, 0.0),
        Size::new((size.width - BAND).max(0.0), BAND),
    );
    frame.with_clip(top, |frame| {
        fill(frame, top.x, 0.0, top.width, BAND, look::WINDOW);
        fill(frame, top.x, BAND - 1.0, top.width, 1.0, look::WEAK);
        for mm in marks(pane.bed_w) {
            let x = (ox + mm as f32 * kx).floor();
            if x < BAND || x > size.width {
                continue;
            }
            let long = (BAND * tick_length(mm, steps)).round();
            fill(frame, x, BAND - long, 1.0, long, look::WEAK);
            if labelled(mm) {
                let at = Point::new(x + 2.0, 0.0);
                write(
                    frame,
                    (mm / 10).to_string(),
                    at,
                    look::SMALL,
                    look::INK,
                    false,
                );
            }
        }
    });

    let left = Rectangle::new(
        Point::new(0.0, BAND),
        Size::new(BAND, (size.height - BAND).max(0.0)),
    );
    frame.with_clip(left, |frame| {
        fill(frame, 0.0, left.y, BAND, left.height, look::WINDOW);
        fill(frame, BAND - 1.0, left.y, 1.0, left.height, look::WEAK);
        for mm in marks(pane.bed_h) {
            let y = (oy + mm as f32 * ky).floor();
            if y < BAND || y > size.height {
                continue;
            }
            let long = (BAND * tick_length(mm, steps)).round();
            fill(frame, BAND - long, y, long, 1.0, look::WEAK);
            // the first number has no room above its mark
            if labelled(mm) {
                let at = Point::new(2.0, (y - 16.0).max(BAND));
                write(
                    frame,
                    (mm / 10).to_string(),
                    at,
                    look::SMALL,
                    look::INK,
                    false,
                );
            }
        }
    });

    fill(frame, 0.0, 0.0, BAND, BAND, look::WINDOW);
    let middle = Point::new(BAND / 2.0, BAND / 2.0);
    write(frame, "cm".to_owned(), middle, look::SMALL, look::INK, true);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::headless::{app, shoot, tell};
    use crate::window::CropField;

    #[test]
    fn a_second_quick_press_nearby_is_a_double_click() {
        let start = Instant::now();
        let soon = start + Duration::from_millis(300);
        let mut held = Held::default();
        let left = MouseButton::Left;
        assert_eq!(
            held.press_left(start, 10.0, 10.0),
            PaneEvent::Press(left, 10.0, 10.0)
        );
        assert_eq!(held.press_left(soon, 13.0, 8.0), PaneEvent::Double);
        // a third one starts over
        assert_eq!(
            held.press_left(soon, 13.0, 8.0),
            PaneEvent::Press(left, 13.0, 8.0)
        );
        let last = Some((start, 10.0, 10.0));
        assert!(!is_double(
            last,
            start + Duration::from_millis(500),
            10.0,
            10.0
        ));
        assert!(!is_double(last, soon, 15.0, 10.0));
    }

    #[test]
    fn a_held_button_keeps_telling_outside_the_view() {
        let out = Point::new(-30.0, 900.0);
        assert_eq!(
            moved(out, true, false),
            Some(PaneEvent::Moved(-30.0, 900.0))
        );
        assert_eq!(moved(out, false, false), None);
        assert!(moved(Point::new(5.0, 5.0), false, true).is_some());
    }

    #[test]
    fn dashes_stay_on_their_edge() {
        let all: Vec<_> = dashes(18.0, 2.0).collect();
        assert_eq!(all, [(0.0, 2.0), (6.0, 4.0), (14.0, 4.0)]);
    }

    #[test]
    fn pictures_of_the_middle() {
        shoot(&mut app(false), "pane_empty");

        let mut a = app(true);
        shoot(&mut a, "pane_group");
        let wheel = Message::Pane(PaneEvent::Wheel(4.0, 400.0, 300.0));
        tell(&mut a, [wheel.clone()]);
        shoot(&mut a, "pane_zoomed");

        let mut a = app(true);
        a.window.pane.show_rulers = true;
        shoot(&mut a, "pane_rulers");
        tell(&mut a, [wheel]);
        shoot(&mut a, "pane_rulers_zoomed");

        let mut a = app(true);
        shoot(&mut a, "pane_crop");
        tell(
            &mut a,
            [
                Message::CropTyped(CropField::X, "30".to_owned()),
                Message::CropTyped(CropField::Y, "40".to_owned()),
                Message::CropTyped(CropField::W, "120".to_owned()),
                Message::CropTyped(CropField::H, "90".to_owned()),
            ],
        );
        shoot(&mut a, "pane_crop");

        tell(
            &mut a,
            [
                Message::CropPlus,
                Message::CardPressed(1),
                Message::MouseReleased,
            ],
        );
        a.window.ruler_tags = vec![
            RulerTag {
                x1: 0.1,
                y1: 0.3,
                x2: 0.9,
                y2: 0.3,
                text: "123.4 mm".to_owned(),
                chosen: true,
            },
            RulerTag {
                x1: 0.1,
                y1: 0.7,
                x2: 0.9,
                y2: 0.8,
                text: "Ruler".to_owned(),
                chosen: false,
            },
        ];
        shoot(&mut a, "pane_scan");
    }
}
