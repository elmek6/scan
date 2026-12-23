//! The Print window: the printer, the controls, and the sheet preview drawn like a technical
//! drawing.

use iced::widget::canvas::{self, Canvas, Frame, Path};
use iced::widget::{Space, column, container, row, scrollable, stack, text};
use iced::{
    Alignment, Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme, mouse,
};

use crate::widgets::{
    FIELD, check, choice, combo, edit, group, icon_button, modal, push, spin, weak, words,
};
use crate::window::{Area, MainWindow, Message, SpinId};
use crate::{icons, look};

/// The width of the whole Print window.
const WIDTH: f32 = 800.0;
/// The width of the Preview group.
const PREVIEW_GROUP: f32 = 300.0;
/// The size of the sheet preview, as `desk` lays the paper out in it.
const AREA: Size = Size::new(280.0, 350.0);
/// What the window needs above and below the scrolled part: title, printer, buttons, gaps.
const FIXED: f32 = 184.0;
/// The width of the labels before the boxes.
const LABEL: f32 = 90.0;
/// How far the dimension lines stand from the paper.
const OFFSET: f32 = 15.0;

/// Draws it.
pub fn view(window: &MainWindow) -> Element<'_, Message> {
    let left = column![range(window), handling(window), picture_group(window)].spacing(6);
    let middle = row![
        scrolled(window, left, Length::Fill),
        scrolled(window, preview(window), Length::Fixed(PREVIEW_GROUP)),
    ]
    .spacing(8);
    let page = column![
        text("Print").size(15).font(look::BOLD),
        printer(window),
        middle,
        buttons(window),
    ]
    .spacing(6)
    .padding(10);
    modal(window, WIDTH, page)
}

/// One side of the window: it scrolls when the window is too low for it.
fn scrolled<'a>(
    window: &MainWindow,
    inside: impl Into<Element<'a, Message>>,
    width: Length,
) -> Element<'a, Message> {
    let high = (window.height - 8.0 - FIXED).max(100.0);
    let list = scrollable(inside)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(6)
                .scroller_width(6)
                .spacing(2),
        ))
        .width(Length::Fill);
    container(list).width(width).max_height(high).into()
}

/// A line of controls, centred on each other.
fn line<'a>() -> iced::widget::Row<'a, Message> {
    row![].spacing(6).align_y(Alignment::Center)
}

/// A label before a box.
fn name<'a>(what: &'a str) -> Element<'a, Message> {
    words(what).width(LABEL).into()
}

/// A value that is cut off, not wrapped, when it is too long.
fn value(what: &str) -> Element<'_, Message> {
    container(words(what).wrapping(text::Wrapping::None))
        .width(Length::Fill)
        .clip(true)
        .into()
}

/// The Printer group.
fn printer(window: &MainWindow) -> Element<'_, Message> {
    let top = line()
        .push(words("Name:"))
        .push(combo(
            &window.printer_items,
            window.printer_index,
            Length::Fill,
            true,
            Message::Printer,
        ))
        .push(push(
            "Properties...",
            None,
            true,
            false,
            Message::PrinterProperties,
        ));
    let shown = |label, what| {
        row![words(label).width(50), value(what)]
            .spacing(6)
            .width(Length::Fill)
    };
    group(
        "Printer",
        column![
            top,
            shown("Status:", &window.printer_status),
            shown("Type:", &window.printer_type),
        ],
    )
}

/// One of the four answers to "which scans".
fn which<'a>(window: &MainWindow, label: &'a str, at: i32) -> Element<'a, Message> {
    let pick = choice(label, window.print_range == at, Message::PrintRange(at));
    container(pick).center_y(22).into()
}

/// The Print Range group.
fn range(window: &MainWindow) -> Element<'_, Message> {
    let mut inside = column![which(window, &window.print_all_label, 0)];
    if window.print_ticked_enabled {
        inside = inside.push(which(window, &window.print_ticked_label, 1));
    }
    if window.print_current_enabled {
        inside = inside.push(which(window, &window.print_current_label, 2));
    }
    inside = inside.push(
        line()
            .push(which(window, "Scans from:", 3))
            .push(spin(window, SpinId::PrintFirst, 90.0, true))
            .push(words("to:"))
            .push(spin(window, SpinId::PrintLast, 90.0, true)),
    );
    inside = inside.push(check(
        "Reverse order",
        window.print_reverse,
        true,
        Message::PrintReverse,
    ));
    group("Print Range", inside)
}

/// The Print Handling group.
fn handling(window: &MainWindow) -> Element<'_, Message> {
    let copies = line()
        .push(name("Copies:"))
        .push(spin(window, SpinId::PrintCopies, 90.0, true))
        .push(check(
            "Collate",
            window.print_collate,
            window.print_copies > 1,
            Message::PrintCollate,
        ));
    let mut scaling = line().push(name("Page Scaling:")).push(combo(
        &window.scale_items,
        window.scale_index,
        Length::Fill,
        true,
        Message::PrintScale,
    ));
    if window.scale_index + 1 == window.scale_items.len() {
        scaling = scaling.push(
            row![
                edit(&window.print_percent, 60, true, Message::PrintPercent),
                words("%")
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        );
    }
    let arrange = line().push(name("Page Arrange:")).push(combo(
        &window.arrange_items,
        window.arrange_index,
        Length::Fill,
        true,
        Message::PrintArrange,
    ));
    let rotate = line().push(name("Page Rotate:")).push(combo(
        &window.rotate_items,
        window.rotate_index,
        Length::Fill,
        true,
        Message::PrintRotate,
    ));
    let auto = row![
        check(
            "Auto-Rotate",
            window.print_auto_rotate,
            true,
            Message::PrintAutoRotate
        ),
        check(
            "Auto-Center",
            window.print_auto_center,
            true,
            Message::PrintAutoCenter
        ),
    ]
    .spacing(12)
    .height(FIELD)
    .align_y(Alignment::Center);
    group(
        "Print Handling",
        column![copies, scaling, arrange, rotate, auto, position(window)],
    )
}

/// The Position line: only without Auto-Center.
fn position(window: &MainWindow) -> Element<'_, Message> {
    let free = !window.print_auto_center;
    let ink = if free { look::INK } else { look::DISABLED };
    line()
        .push(words("Position:   X:").color(ink))
        .push(edit(&window.print_pos_x, 70, free, Message::PrintX))
        .push(words("Y:").color(ink))
        .push(edit(&window.print_pos_y, 70, free, Message::PrintY))
        .push(words("mm"))
        .into()
}

/// The Image group.
fn picture_group(window: &MainWindow) -> Element<'_, Message> {
    let resolution = line().push(name("Resolution:")).push(combo(
        &window.resolution_items,
        window.resolution_index,
        Length::Fill,
        window.resolution_enabled,
        Message::PrintResolution,
    ));
    let what = ["Scans and rulers".to_owned(), "Scans only".to_owned()];
    let what = line().push(name("Print What:")).push(combo(
        &what,
        window.what_index,
        Length::Fill,
        true,
        Message::PrintWhat,
    ));
    group("Image", column![resolution, what])
}

/// The Preview group.
fn preview(window: &MainWindow) -> Element<'_, Message> {
    let layer = |part| {
        Canvas::new(Sheet { window, part })
            .width(AREA.width)
            .height(AREA.height)
    };
    let sheet = stack![layer(Part::Paper), scans(window), layer(Part::Over)];
    let mut inside = column![
        container(sheet).center_x(Length::Fill),
        steps(window),
        words(format!("Scan:  {}", window.print_scan_info)),
        row![
            words(format!("Paper:  {}", window.print_paper_info)).width(Length::Fill),
            weak("Units: mm")
        ],
    ];
    // its line is always there, so that the window does not change its height
    let hint = if !window.print_auto_center && !window.preview_items.is_empty() {
        "Drag the scan in the preview to place it."
    } else {
        " "
    };
    inside = inside.push(weak(hint));
    group("Preview", inside)
}

/// The scans, in a layer of their own that is as big as the paper: what reaches past the sheet
/// is cut off. (A canvas cannot clip pictures by itself.)
fn scans(window: &MainWindow) -> Element<'_, Message> {
    let paper = Grid::new(window.scale_factor).rect(window.paper);
    let pictures = Canvas::new(Sheet {
        window,
        part: Part::Scans,
    })
    .width(paper.width)
    .height(paper.height);
    let cut = stack![
        Space::new().width(paper.width).height(paper.height),
        pictures
    ]
    .clip(true);
    container(cut)
        .padding(Padding {
            top: paper.y,
            left: paper.x,
            ..Padding::ZERO
        })
        .into()
}

/// First, previous, the sheet's number, next, last.
fn steps(window: &MainWindow) -> Element<'_, Message> {
    let step = |icon: &str, tip: &'static str, enabled, at| {
        icon_button(
            icons::icon(icon).as_ref(),
            16.0,
            tip,
            enabled,
            Message::SheetStep(at),
        )
    };
    let back = window.sheet_back_enabled;
    let on = window.sheet_on_enabled;
    let all = row![
        step("resultset_first", "First sheet", back, 0),
        step("resultset_previous", "Previous sheet", back, 1),
        container(words(window.sheet_label.as_str())).center_x(70),
        step("resultset_next", "Next sheet", on, 2),
        step("resultset_last", "Last sheet", on, 3),
    ]
    .spacing(2)
    .align_y(Alignment::Center);
    container(all).center_x(Length::Fill).into()
}

/// Print and Cancel.
fn buttons(window: &MainWindow) -> Element<'_, Message> {
    row![
        Space::new().width(Length::Fill),
        push(
            "Print",
            icons::icon("printer").as_ref(),
            window.print_ok_enabled,
            true,
            Message::PrintDone(true)
        ),
        push("Cancel", None, true, false, Message::PrintDone(false)),
    ]
    .spacing(6)
    .into()
}

/// A layer of the preview. Pictures are drawn over lines of the same layer, hence three.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// The shadow, the sheet and its measurements.
    Paper,
    /// The scans.
    Scans,
    /// The printable area, the scans' edges; it takes the mouse.
    Over,
}

/// One layer of the sheet preview.
struct Sheet<'a> {
    window: &'a MainWindow,
    part: Part,
}

/// Puts logical places on the screen's own pixels, so that edges are sharp.
#[derive(Clone, Copy)]
struct Grid {
    scale: f32,
}

impl Grid {
    fn new(scale: f32) -> Self {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        Self { scale }
    }

    /// The nearest pixel edge.
    fn snap(self, v: f32) -> f32 {
        (v * self.scale).round() / self.scale
    }

    /// The thickness of a thin line.
    fn thin(self) -> f32 {
        self.scale.round().max(1.0) / self.scale
    }

    /// `area` with its edges on pixels.
    fn rect(self, area: Area) -> Rectangle {
        let (x, y) = (self.snap(area.x), self.snap(area.y));
        Rectangle {
            x,
            y,
            width: self.snap(area.x + area.w) - x,
            height: self.snap(area.y + area.h) - y,
        }
    }
}

fn fill(frame: &mut Frame, x: f32, y: f32, width: f32, height: f32, color: Color) {
    if width > 0.0 && height > 0.0 {
        frame.fill_rectangle(Point::new(x, y), Size::new(width, height), color);
    }
}

/// The four edges of `r`, inside it, cut to `clip`.
fn outline(frame: &mut Frame, r: Rectangle, thin: f32, color: Color, clip: Rectangle) {
    let edges = [
        (r.x, r.y, r.width, thin),
        (r.x, r.y + r.height - thin, r.width, thin),
        (r.x, r.y, thin, r.height),
        (r.x + r.width - thin, r.y, thin, r.height),
    ];
    for (x, y, width, height) in edges {
        let edge = Rectangle {
            x,
            y,
            width,
            height,
        };
        if let Some(seen) = edge.intersection(&clip) {
            fill(frame, seen.x, seen.y, seen.width, seen.height, color);
        }
    }
}

/// A thin dotted line around `r`: two pixels on, two off.
fn dotted(frame: &mut Frame, r: Rectangle, grid: Grid, color: Color) {
    let thin = grid.thin();
    let dash = 2.0 * thin;
    let mut x = 0.0;
    while x < r.width {
        let long = dash.min(r.width - x);
        fill(frame, r.x + x, r.y, long, thin, color);
        fill(frame, r.x + x, r.y + r.height - thin, long, thin, color);
        x += 2.0 * dash;
    }
    let mut y = 0.0;
    while y < r.height {
        let long = dash.min(r.height - y);
        fill(frame, r.x, r.y + y, thin, long, color);
        fill(frame, r.x + r.width - thin, r.y + y, thin, long, color);
        y += 2.0 * dash;
    }
}

/// A small filled arrow head with its point at `tip`, coming from `from` (a unit direction).
fn head(frame: &mut Frame, tip: Point, from: (f32, f32)) {
    let (dx, dy) = from;
    let back = Point::new(tip.x + dx * 7.0, tip.y + dy * 7.0);
    let path = Path::new(|p| {
        p.move_to(tip);
        p.line_to(Point::new(back.x - dy * 2.5, back.y + dx * 2.5));
        p.line_to(Point::new(back.x + dy * 2.5, back.y - dx * 2.5));
        p.close();
    });
    frame.fill(&path, look::WEAK);
}

/// Words centred on `at`, on a patch of the ground `wide` px wide.
fn tag(frame: &mut Frame, grid: Grid, what: &str, at: Point, ground: Color, ink: Color) {
    // the letters are about 6.5 px wide
    let wide = what.chars().count() as f32 * 6.5 + 4.0;
    fill(
        frame,
        grid.snap(at.x - wide / 2.0),
        grid.snap(at.y - 8.0),
        grid.snap(wide),
        16.0,
        ground,
    );
    frame.fill_text(canvas::Text {
        content: what.to_owned(),
        position: Point::new(grid.snap(at.x), grid.snap(at.y)),
        color: ink,
        size: look::TEXT.into(),
        font: look::FONT,
        align_x: text::Alignment::Center,
        align_y: iced::alignment::Vertical::Center,
        ..canvas::Text::default()
    });
}

impl Sheet<'_> {
    fn nothing(&self) -> bool {
        self.window.preview_items.is_empty() && !self.window.print_ok_enabled
    }

    fn draw_paper(&self, frame: &mut Frame, grid: Grid) {
        let paper = grid.rect(self.window.paper);
        if paper.width <= 0.0 || paper.height <= 0.0 {
            return;
        }
        // a soft shadow: faint sheets on top of each other, each one wider
        for spread in [4.0, 3.0, 2.0, 1.0, 0.0] {
            let path = Path::rounded_rectangle(
                Point::new(paper.x + 3.0 - spread, paper.y + 3.0 - spread),
                Size::new(paper.width + 2.0 * spread, paper.height + 2.0 * spread),
                (spread + 1.0).into(),
            );
            frame.fill(&path, Color::from_rgba8(0, 0, 0, 0.055));
        }
        fill(
            frame,
            paper.x,
            paper.y,
            paper.width,
            paper.height,
            Color::WHITE,
        );
        self.draw_sizes(frame, grid, paper);
    }

    /// The width above the sheet and the height left of it, in mm.
    fn draw_sizes(&self, frame: &mut Frame, grid: Grid, paper: Rectangle) {
        let thin = grid.thin();
        let ink = look::WEAK;
        let (right, bottom) = (paper.x + paper.width, paper.y + paper.height);

        let y = grid.snap(paper.y - OFFSET);
        fill(frame, paper.x, y, paper.width, thin, ink);
        for x in [paper.x, right - thin] {
            fill(frame, x, y - 5.0, thin, OFFSET + 2.0, ink);
        }
        let middle = y + thin / 2.0;
        head(frame, Point::new(paper.x + thin, middle), (1.0, 0.0));
        head(frame, Point::new(right - thin, middle), (-1.0, 0.0));

        let x = grid.snap(paper.x - OFFSET);
        fill(frame, x, paper.y, thin, paper.height, ink);
        for y in [paper.y, bottom - thin] {
            fill(frame, x - 5.0, y, OFFSET + 2.0, thin, ink);
        }
        let centre = x + thin / 2.0;
        head(frame, Point::new(centre, paper.y + thin), (0.0, 1.0));
        head(frame, Point::new(centre, bottom - thin), (0.0, -1.0));

        let across = Point::new(paper.x + paper.width / 2.0, y);
        let down = Point::new(x, paper.y + paper.height / 2.0);
        let window = self.window;
        tag(
            frame,
            grid,
            &window.paper_w_label,
            across,
            look::WINDOW,
            look::INK,
        );
        tag(
            frame,
            grid,
            &window.paper_h_label,
            down,
            look::WINDOW,
            look::INK,
        );
    }

    fn draw_scans(&self, frame: &mut Frame, grid: Grid) {
        // this layer starts at the paper's corner
        let paper = grid.rect(self.window.paper);
        let back = iced::Vector::new(paper.x, paper.y);
        for item in &self.window.preview_items {
            frame.draw_image(placed(grid, item) - back, &item.picture);
        }
    }

    fn draw_over(&self, frame: &mut Frame, grid: Grid) {
        let paper = grid.rect(self.window.paper);
        let thin = grid.thin();
        for item in &self.window.preview_items {
            let edge = Color::from_rgb8(0x96, 0x96, 0x96);
            outline(frame, placed(grid, item), thin, edge, paper);
        }
        dotted(
            frame,
            grid.rect(self.window.printable),
            grid,
            Color::from_rgb8(0x9c, 0x9c, 0x9c),
        );
        outline(
            frame,
            paper,
            thin,
            Color::from_rgb8(0x76, 0x76, 0x76),
            paper,
        );
        if self.nothing() {
            let centre = Point::new(paper.x + paper.width / 2.0, paper.y + paper.height / 2.0);
            tag(
                frame,
                grid,
                "Nothing to print",
                centre,
                Color::WHITE,
                look::WEAK,
            );
        }
    }

    /// Whether a scan can be dragged now.
    fn movable(&self) -> bool {
        self.part == Part::Over
            && !self.window.print_auto_center
            && !self.window.preview_items.is_empty()
    }
}

/// Where a scan is drawn.
fn placed(grid: Grid, item: &crate::window::PreviewItem) -> Rectangle {
    Rectangle {
        x: grid.snap(item.x),
        y: grid.snap(item.y),
        width: grid.snap(item.w),
        height: grid.snap(item.h),
    }
}

impl canvas::Program<Message> for Sheet<'_> {
    /// The left button is held, having gone down on the sheet.
    type State = bool;

    fn update(
        &self,
        held: &mut bool,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if self.part != Part::Over {
            return None;
        }
        // also outside the preview, and outside the scrolled part, while the button is held
        let at = cursor
            .land()
            .position()
            .map(|p| Point::new(p.x - bounds.x, p.y - bounds.y));
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if self.movable() =>
            {
                let at = cursor.position_in(bounds)?;
                *held = true;
                Some(canvas::Action::publish(Message::SheetPressed(at.x, at.y)).and_capture())
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if *held => {
                let at = at?;
                Some(canvas::Action::publish(Message::SheetMoved(at.x, at.y)).and_capture())
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if *held => {
                *held = false;
                Some(canvas::Action::publish(Message::SheetReleased))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _held: &bool,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let grid = Grid::new(self.window.scale_factor);
        match self.part {
            Part::Paper => self.draw_paper(&mut frame, grid),
            Part::Scans => self.draw_scans(&mut frame, grid),
            Part::Over => self.draw_over(&mut frame, grid),
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        held: &bool,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if *held {
            return mouse::Interaction::Grabbing;
        }
        let paper = self.window.paper;
        let over = cursor.position_in(bounds).is_some_and(|p| {
            (paper.x..=paper.x + paper.w).contains(&p.x)
                && (paper.y..=paper.y + paper.h).contains(&p.y)
        });
        if over && self.movable() {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::app::App;
    use crate::headless::{app, shoot, tell};

    /// The Print window over `scans` cards. Asks Windows for the printers; prints nothing.
    fn opened(scans: usize) -> App {
        let mut app = app(true);
        for _ in 1..scans {
            tell(&mut app, [Message::CropPlus]);
        }
        tell(&mut app, [Message::Command(Action::Print)]);
        app
    }

    fn picture(app: &mut App, name: &str) {
        shoot(app, name);
    }

    #[test]
    fn the_print_window_is_drawn() {
        let mut app = opened(3);
        if !app.window.print_visible {
            return; // no printer on this computer
        }
        picture(&mut app, "print_default");
        let w = &app.window;
        let (paper, count) = (w.paper, w.arrange_items.len());
        assert!(paper.w > 0.0 && count > 2);

        tell(&mut app, [Message::PrintArrange(1)]);
        picture(&mut app, "print_two_up");
        tell(&mut app, [Message::PrintArrange(2)]);
        picture(&mut app, "print_four_up");
        tell(
            &mut app,
            [Message::PrintArrange(0), Message::PrintRotate(1)],
        );
        picture(&mut app, "print_rotated");
        tell(
            &mut app,
            [Message::PrintRotate(0), Message::PrintAutoCenter(false)],
        );
        picture(&mut app, "print_free");
        let last = app.window.scale_items.len() - 1;
        tell(
            &mut app,
            [
                Message::PrintScale(last),
                Message::PrintPercent("180".to_owned()),
                Message::PrintRange(3),
                Message::SpinStep(SpinId::PrintFirst, 1),
                Message::SpinStep(SpinId::PrintCopies, 1),
            ],
        );
        picture(&mut app, "print_custom_range");
        (app.window.width, app.window.height) = (900.0, 560.0);
        picture(&mut app, "print_small");
        (app.window.width, app.window.height) = (1300.0, 820.0);
        // a printer with a margin: the dotted line of the printable area
        let paper = app.window.paper;
        app.window.printable = Area {
            x: paper.x + 8.0,
            y: paper.y + 8.0,
            w: paper.w - 16.0,
            h: paper.h - 16.0,
        };
        picture(&mut app, "print_margin");
        app.window.preview_items.clear();
        app.window.print_ok_enabled = false;
        picture(&mut app, "print_nothing");
    }
}
