//! The arithmetic of the middle view: how big the picture is drawn, where it stands, zooming
//! about a point, dragging it, and the marks of the coordinate rulers. No window library here.
//! All sizes are logical pixels of the view.

/// The width of a coordinate ruler's band.
pub const BAND: f32 = 22.0;
/// The most the picture is enlarged over "fit to the view".
const MOST: f32 = 64.0;
/// The thickness of the scroll bars of a picture bigger than the room.
pub const BAR: f32 = 10.0;
/// The shortest handle of a scroll bar: it can still be caught at the biggest zoom.
const LEAST_HANDLE: f32 = 24.0;

/// Which way a scroll bar moves the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// The bar at the bottom.
    Across,
    /// The bar at the right.
    Down,
}

impl Axis {
    /// The part of `(across, down)` this axis is about.
    fn of(self, pair: (f32, f32)) -> f32 {
        match self {
            Self::Across => pair.0,
            Self::Down => pair.1,
        }
    }
}

/// A scroll bar, measured along itself from the start of the room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// How long the whole bar is.
    pub track: f32,
    /// Where its handle begins.
    pub from: f32,
    /// How long the handle is.
    pub handle: f32,
}

/// What the held mouse moves: where the mouse and the picture were when it began.
#[derive(Debug, Clone, Copy)]
enum Drag {
    Picture((f32, f32), (f32, f32)),
    Bar(Axis, f32, f32),
}

/// The middle view: the room it has, the picture in it, and how it is zoomed and moved.
#[derive(Debug, Clone, Default)]
pub struct Pane {
    /// The room of the whole view, ruler bands included.
    pub size: (f32, f32),
    /// The coordinate rulers are shown.
    pub show_rulers: bool,
    /// The size of the picture shown (at most 4000 px on a side).
    pub picture_w: f32,
    /// See `picture_w`.
    pub picture_h: f32,
    /// The width of the picture itself, in its own pixels.
    pub picture_full_w: f32,
    /// What the picture covers, in mm.
    pub bed_w: f32,
    /// See `bed_w`.
    pub bed_h: f32,
    /// How much bigger than "fit to the view" it is drawn.
    pub zoom: f32,
    /// The zoom before 1:1 was chosen with the zoom button (0: none).
    zoom_before: f32,
    /// How far the picture is moved (0 or less).
    view: (f32, f32),
    /// The picture or a scroll bar is being dragged.
    drag: Option<Drag>,
}

impl Pane {
    /// An empty view.
    #[must_use]
    pub fn new() -> Self {
        Self {
            size: (800.0, 600.0),
            picture_w: 1.0,
            picture_h: 1.0,
            picture_full_w: 1.0,
            bed_w: 216.0,
            bed_h: 297.0,
            zoom: 1.0,
            ..Self::default()
        }
    }

    /// The part of the view the ruler bands take.
    #[must_use]
    pub fn band(&self) -> f32 {
        if self.show_rulers { BAND } else { 0.0 }
    }

    /// The room left for the picture.
    #[must_use]
    pub fn room(&self) -> (f32, f32) {
        (
            (self.size.0 - self.band()).max(1.0),
            (self.size.1 - self.band()).max(1.0),
        )
    }

    fn fit_scale(&self) -> f32 {
        let (w, h) = self.room();
        if self.picture_w > 0.0 && self.picture_h > 0.0 {
            (w / self.picture_w).min(h / self.picture_h)
        } else {
            1.0
        }
    }

    /// The scale at which one pixel of the picture itself takes one screen pixel.
    fn actual_scale(&self) -> f32 {
        if self.picture_w > 0.0 {
            self.picture_full_w.max(1.0) / self.picture_w
        } else {
            1.0
        }
    }

    /// Screen pixels per pixel of the picture shown.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.fit_scale() * self.zoom
    }

    /// The size the picture is drawn at.
    #[must_use]
    pub fn drawn(&self) -> (f32, f32) {
        let k = self.scale();
        (self.picture_w * k, self.picture_h * k)
    }

    /// Screen pixels per mm, across and down.
    #[must_use]
    pub fn px_per_mm(&self) -> (f32, f32) {
        let (w, h) = self.drawn();
        let per = |px: f32, mm: f32| if mm > 0.0 && px > 0.0 { px / mm } else { 1.0 };
        (per(w, self.bed_w), per(h, self.bed_h))
    }

    /// The zoom as shown: 100 is one pixel of the picture on one pixel of the screen.
    #[must_use]
    pub fn percent(&self) -> f32 {
        self.drawn().0 / self.picture_full_w.max(1.0) * 100.0
    }

    /// Where the drawn picture's top left corner is in the view, bands included.
    #[must_use]
    pub fn origin(&self) -> (f32, f32) {
        let ((rw, rh), (w, h)) = (self.room(), self.drawn());
        let band = self.band();
        (
            band + ((rw - w) / 2.0).max(0.0) + self.view.0,
            band + ((rh - h) / 2.0).max(0.0) + self.view.1,
        )
    }

    /// A place of the view in mm of the bed.
    #[must_use]
    pub fn to_mm(&self, x: f32, y: f32) -> (f64, f64) {
        let ((ox, oy), (kx, ky)) = (self.origin(), self.px_per_mm());
        (f64::from((x - ox) / kx), f64::from((y - oy) / ky))
    }

    /// A place of the view as parts (0..1) of the picture.
    #[must_use]
    pub fn to_part(&self, x: f32, y: f32) -> (f32, f32) {
        let ((ox, oy), (w, h)) = (self.origin(), self.drawn());
        ((x - ox) / w.max(1.0), (y - oy) / h.max(1.0))
    }

    /// Whether this place of the view is on the picture.
    #[must_use]
    pub fn on_picture(&self, x: f32, y: f32) -> bool {
        let (fx, fy) = self.to_part(x, y);
        x >= self.band()
            && y >= self.band()
            && (0.0..=1.0).contains(&fx)
            && (0.0..=1.0).contains(&fy)
    }

    /// Keeps the picture from leaving the view (after the view or the picture changed).
    pub fn settle(&mut self) {
        let ((rw, rh), (w, h)) = (self.room(), self.drawn());
        self.view.0 = self.view.0.min(0.0).max((rw - w).min(0.0));
        self.view.1 = self.view.1.min(0.0).max((rh - h).min(0.0));
    }

    /// Zooms to `zoom`; the point of the picture at `(x, y)` of the view stays there.
    pub fn zoom_at(&mut self, zoom: f32, x: f32, y: f32) {
        if !zoom.is_finite() {
            return;
        }
        let (fx, fy) = self.to_part(x, y);
        // down to "fit", or to 1:1 when fitting enlarges a small picture
        let least = (self.actual_scale() / self.fit_scale().max(1e-6)).min(1.0);
        self.zoom = zoom.min(MOST).max(least);
        self.view = (0.0, 0.0);
        let ((ox, oy), (w, h)) = (self.origin(), self.drawn());
        self.view = (x - ox - fx * w, y - oy - fy * h);
        self.settle();
    }

    /// The wheel turned `notches` at `(x, y)`: each zooms by a quarter, stopping at "fit".
    pub fn wheel(&mut self, notches: f32, x: f32, y: f32) {
        if notches == 0.0 || !notches.is_finite() {
            return;
        }
        let zoom = self.zoom * 1.25_f32.powf(notches);
        let crosses = (self.zoom - 1.0) * (zoom - 1.0) < 0.0;
        self.zoom_at(if crosses { 1.0 } else { zoom }, x, y);
    }

    /// Shows the picture at `percent` (100 is 1:1), about the middle of the view.
    pub fn set_percent(&mut self, percent: f32) {
        let zoom = percent / 100.0 * self.actual_scale() / self.fit_scale().max(1e-6);
        let ((w, h), band) = (self.room(), self.band());
        self.zoom_at(zoom, band + w / 2.0, band + h / 2.0);
    }

    /// The whole picture in the view.
    pub fn fit(&mut self) {
        self.zoom = 1.0;
        self.zoom_before = 0.0;
        self.view = (0.0, 0.0);
    }

    /// 1:1, or back to the zoom before when it is 1:1 already.
    pub fn toggle_actual(&mut self) {
        if (self.percent() - 100.0).abs() < 0.5 && self.zoom_before > 0.0 {
            let ((w, h), band) = (self.room(), self.band());
            self.zoom_at(self.zoom_before, band + w / 2.0, band + h / 2.0);
            self.zoom_before = 0.0;
            return;
        }
        self.zoom_before = self.zoom;
        self.set_percent(100.0);
    }

    /// Forgets the zoom to go back to (another size was chosen from the list).
    pub fn forget_zoom(&mut self) {
        self.zoom_before = 0.0;
    }

    /// The scroll bar of this axis; `None` while the picture fits.
    #[must_use]
    pub fn bar(&self, axis: Axis) -> Option<Bar> {
        let (room, drawn) = (self.room(), self.drawn());
        let big = |axis: Axis| axis.of(drawn) > axis.of(room) + 0.5;
        if !big(axis) {
            return None;
        }
        // the two meet in the corner: each leaves it free
        let other = match axis {
            Axis::Across => Axis::Down,
            Axis::Down => Axis::Across,
        };
        let (seen, whole) = (axis.of(room), axis.of(drawn));
        let track = (seen - if big(other) { BAR } else { 0.0 }).max(1.0);
        let handle = (seen / whole * track).max(LEAST_HANDLE).min(track);
        let gone = (-axis.of(self.view) / (whole - seen)).clamp(0.0, 1.0);
        Some(Bar {
            track,
            from: gone * (track - handle),
            handle,
        })
    }

    /// The scroll bar at this place of the view.
    #[must_use]
    pub fn bar_at(&self, x: f32, y: f32) -> Option<Axis> {
        let along = |axis: Axis| {
            let at = axis.of((x, y)) - self.band();
            self.bar(axis).is_some_and(|b| (0.0..b.track).contains(&at))
        };
        if (self.size.0 - BAR..self.size.0).contains(&x) && along(Axis::Down) {
            Some(Axis::Down)
        } else if (self.size.1 - BAR..self.size.1).contains(&y) && along(Axis::Across) {
            Some(Axis::Across)
        } else {
            None
        }
    }

    /// The mouse went down on a scroll bar: its handle is held; beside the handle the picture
    /// first moves on by one room.
    pub fn bar_press(&mut self, axis: Axis, x: f32, y: f32) {
        let Some(bar) = self.bar(axis) else {
            return;
        };
        let mouse = axis.of((x, y));
        let at = mouse - self.band();
        let page = axis.of(self.room());
        if at < bar.from {
            self.scroll(axis, axis.of(self.view) + page);
        } else if at >= bar.from + bar.handle {
            self.scroll(axis, axis.of(self.view) - page);
        }
        self.drag = Some(Drag::Bar(axis, mouse, axis.of(self.view)));
    }

    fn scroll(&mut self, axis: Axis, view: f32) {
        match axis {
            Axis::Across => self.view.0 = view,
            Axis::Down => self.view.1 = view,
        }
        self.settle();
    }

    /// A drag of the picture begins with the mouse here.
    pub fn pan_start(&mut self, x: f32, y: f32) {
        self.drag = Some(Drag::Picture((x, y), self.view));
    }

    /// Whether the picture itself is being dragged.
    #[must_use]
    pub fn panning(&self) -> bool {
        matches!(self.drag, Some(Drag::Picture(..)))
    }

    /// Whether the picture or a scroll bar is being dragged.
    #[must_use]
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The mouse went here while the picture or a scroll bar is dragged.
    pub fn drag_to(&mut self, x: f32, y: f32) {
        match self.drag {
            Some(Drag::Picture((mx, my), (vx, vy))) => {
                self.view = (vx + x - mx, vy + y - my);
                self.settle();
            }
            Some(Drag::Bar(axis, mouse, view)) => {
                let Some(bar) = self.bar(axis) else {
                    return;
                };
                let hidden = axis.of(self.drawn()) - axis.of(self.room());
                let way = (bar.track - bar.handle).max(1.0);
                self.scroll(axis, view - (axis.of((x, y)) - mouse) / way * hidden);
            }
            None => {}
        }
    }

    /// The drag is over.
    pub fn drag_end(&mut self) {
        self.drag = None;
    }

    /// How far apart the ruler's ticks and its numbers are, in mm (ScanIt's own `paint_ruler`):
    /// ticks at least 5 px apart, numbers at least 45 px.
    #[must_use]
    pub fn ruler_steps(&self) -> (i32, i32) {
        let k = self.px_per_mm().0;
        let tick = [1, 2, 5, 10, 20, 50]
            .into_iter()
            .find(|mm| k * *mm as f32 >= 5.0)
            .unwrap_or(100);
        let label = [10, 20, 50, 100, 200]
            .into_iter()
            .find(|mm| k * *mm as f32 >= 45.0 && mm % tick == 0)
            .unwrap_or(500);
        (tick, label)
    }
}

/// How long the tick at `mm` is, as a part of the band.
#[must_use]
pub fn tick_length(mm: i32, (tick, label): (i32, i32)) -> f32 {
    if mm % label.max(1) == 0 {
        0.6
    } else if mm % (tick * 5).max(1) == 0 {
        0.35
    } else {
        0.2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane() -> Pane {
        Pane {
            size: (500.0, 400.0),
            picture_w: 1000.0,
            picture_h: 1000.0,
            picture_full_w: 1000.0,
            bed_w: 200.0,
            bed_h: 200.0,
            ..Pane::new()
        }
    }

    #[test]
    fn a_fitted_picture_stands_in_the_middle() {
        let p = pane();
        assert_eq!(p.drawn(), (400.0, 400.0));
        assert_eq!(p.origin(), (50.0, 0.0));
        assert_eq!(p.px_per_mm(), (2.0, 2.0));
        assert_eq!(p.to_mm(250.0, 200.0), (100.0, 100.0));
        assert!((p.percent() - 40.0).abs() < 1e-3);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_mouse() {
        let mut p = pane();
        let before = p.to_part(300.0, 250.0);
        p.wheel(4.0, 300.0, 250.0);
        let after = p.to_part(300.0, 250.0);
        assert!(p.zoom > 2.0);
        assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3);
        // back past "fit" it stops there
        p.wheel(-1.0, 300.0, 250.0);
        p.wheel(-9.0, 300.0, 250.0);
        assert!((p.zoom - 1.0).abs() < 1e-6);
        assert_eq!(p.origin(), (50.0, 0.0));
    }

    #[test]
    fn the_zoom_button_goes_to_1_1_and_back() {
        let mut p = pane();
        p.toggle_actual();
        assert!((p.percent() - 100.0).abs() < 1e-2);
        p.toggle_actual();
        assert!((p.percent() - 40.0).abs() < 1e-2);
    }

    #[test]
    fn a_small_picture_can_be_shown_at_its_own_size() {
        let mut p = Pane {
            picture_w: 100.0,
            picture_h: 100.0,
            picture_full_w: 100.0,
            ..pane()
        };
        assert!(p.percent() > 100.0);
        p.set_percent(100.0);
        assert!((p.percent() - 100.0).abs() < 1e-2);
    }

    #[test]
    fn a_drag_never_shows_past_the_edge() {
        let mut p = pane();
        p.set_percent(100.0);
        p.pan_start(100.0, 100.0);
        p.drag_to(9000.0, 9000.0);
        assert_eq!(p.origin(), (0.0, 0.0));
        p.drag_to(-9000.0, -9000.0);
        assert_eq!(p.origin(), (-500.0, -600.0));
        p.drag_end();
        assert!(!p.panning());
    }

    #[test]
    fn a_scroll_bar_moves_the_picture() {
        let mut p = pane();
        assert_eq!(p.bar(Axis::Down), None);
        assert_eq!(p.bar_at(495.0, 100.0), None);
        p.set_percent(100.0);
        p.pan_start(0.0, 0.0);
        p.drag_to(9000.0, 9000.0);
        p.drag_end();
        // 400 of 1000 seen, less the corner
        let bar = p.bar(Axis::Down).unwrap();
        assert_eq!((bar.track, bar.from, bar.handle), (390.0, 0.0, 156.0));
        assert_eq!(p.bar_at(495.0, 100.0), Some(Axis::Down));
        assert_eq!(p.bar_at(100.0, 395.0), Some(Axis::Across));
        assert_eq!(p.bar_at(495.0, 395.0), None);
        // the handle follows the mouse to the end and not past it
        p.bar_press(Axis::Down, 495.0, 100.0);
        assert!(p.dragging() && !p.panning());
        p.drag_to(495.0, 217.0);
        assert!((p.origin().1 + 300.0).abs() < 0.1);
        p.drag_to(495.0, 9000.0);
        assert_eq!(p.origin(), (0.0, -600.0));
        p.drag_end();
        // beside the handle: one room back
        p.bar_press(Axis::Down, 495.0, 5.0);
        assert_eq!(p.origin(), (0.0, -200.0));
    }

    #[test]
    fn a_handle_can_be_caught_at_the_biggest_zoom() {
        let mut p = pane();
        p.wheel(60.0, 250.0, 200.0);
        for axis in [Axis::Across, Axis::Down] {
            let bar = p.bar(axis).unwrap();
            assert_eq!(bar.handle, LEAST_HANDLE);
            assert!(bar.from + bar.handle <= bar.track);
        }
    }

    #[test]
    fn ruler_marks_keep_their_distance() {
        let p = pane();
        assert_eq!(p.ruler_steps(), (5, 50));
        assert!(tick_length(50, (5, 50)) > tick_length(25, (5, 50)));
    }
}
