//! What the mouse does to the crop box on the preview, without Slint (ScanIt's own
//! `preview.Grip` and `PreviewPane._dragged`): its edges and corners resize it, its inside moves
//! it, a drag anywhere else draws a new one. All in bed mm; how near counts as "on an edge" is
//! given in mm too, since the view's scale is known only to the window.

use scanplus_core::model::Rect;

/// A crop box smaller than this on a side, in mm, is not kept (ScanIt's own `MIN_MM`).
pub const MIN_MM: f64 = 2.0;

/// Which part of the crop box the mouse holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    /// The whole box moves.
    Move,
    /// The left edge.
    Left,
    /// The right edge.
    Right,
    /// The top edge.
    Top,
    /// The bottom edge.
    Bottom,
    /// The top left corner.
    TopLeft,
    /// The top right corner.
    TopRight,
    /// The bottom left corner.
    BottomLeft,
    /// The bottom right corner.
    BottomRight,
    /// A new box: the far corner follows the mouse.
    New,
}

/// The mouse pointer shape over a grip, as the window numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    /// Draw a new box.
    Cross,
    /// Move the box.
    Move,
    /// Left or right.
    Horizontal,
    /// Up or down.
    Vertical,
    /// Top left to bottom right.
    Falling,
    /// Bottom left to top right.
    Rising,
}

impl Pointer {
    /// The number the window's `crop-pointer` property takes.
    #[must_use]
    pub fn index(self) -> i32 {
        match self {
            Self::Cross => 0,
            Self::Move => 1,
            Self::Horizontal => 2,
            Self::Vertical => 3,
            Self::Falling => 4,
            Self::Rising => 5,
        }
    }
}

impl Grip {
    /// Which edges it moves: (left, top, right, bottom).
    fn edges(self) -> (bool, bool, bool, bool) {
        match self {
            Self::Move => (true, true, true, true),
            Self::Left => (true, false, false, false),
            Self::Right => (false, false, true, false),
            Self::Top => (false, true, false, false),
            Self::Bottom => (false, false, false, true),
            Self::TopLeft => (true, true, false, false),
            Self::TopRight => (false, true, true, false),
            Self::BottomLeft => (true, false, false, true),
            Self::BottomRight | Self::New => (false, false, true, true),
        }
    }

    /// The pointer shown over it.
    #[must_use]
    pub fn pointer(self) -> Pointer {
        match self {
            Self::New => Pointer::Cross,
            Self::Move => Pointer::Move,
            Self::Left | Self::Right => Pointer::Horizontal,
            Self::Top | Self::Bottom => Pointer::Vertical,
            Self::TopLeft | Self::BottomRight => Pointer::Falling,
            Self::TopRight | Self::BottomLeft => Pointer::Rising,
        }
    }
}

/// A box over (nearly) the whole bed cannot be moved; dragging inside it draws a new one.
fn covers_bed(crop: Rect, bed_w: f64, bed_h: f64) -> bool {
    crop.w * crop.h >= 0.97 * bed_w * bed_h
}

/// The part of `crop` under `p` (mm); `grab` is how near an edge counts, in mm across and
/// down. [`Grip::New`] anywhere else.
#[must_use]
pub fn grip_at(crop: Rect, p: (f64, f64), grab: (f64, f64), bed: (f64, f64)) -> Grip {
    let (gx, gy) = grab;
    let near_l = (p.0 - crop.x).abs() <= gx;
    let near_r = (p.0 - crop.right()).abs() <= gx;
    let near_t = (p.1 - crop.y).abs() <= gy;
    let near_b = (p.1 - crop.bottom()).abs() <= gy;
    let in_x = crop.x - gx <= p.0 && p.0 <= crop.right() + gx;
    let in_y = crop.y - gy <= p.1 && p.1 <= crop.bottom() + gy;
    if !(in_x && in_y) {
        return Grip::New;
    }
    match (near_l, near_t, near_r, near_b) {
        (true, true, _, _) => Grip::TopLeft,
        (_, true, true, _) => Grip::TopRight,
        (true, _, _, true) => Grip::BottomLeft,
        (_, _, true, true) => Grip::BottomRight,
        (true, ..) => Grip::Left,
        (_, _, true, _) => Grip::Right,
        (_, true, ..) => Grip::Top,
        (.., true) => Grip::Bottom,
        _ => {
            let inside =
                crop.x <= p.0 && p.0 <= crop.right() && crop.y <= p.1 && p.1 <= crop.bottom();
            if inside && !covers_bed(crop, bed.0, bed.1) {
                Grip::Move
            } else {
                Grip::New
            }
        }
    }
}

/// The box after dragging `grip` of `start` by `(dx, dy)` mm, kept on a bed of `bed` mm.
#[must_use]
pub fn dragged(grip: Grip, start: Rect, dx: f64, dy: f64, bed: (f64, f64)) -> Rect {
    let (w, h) = bed;
    if grip == Grip::Move {
        return Rect::new(start.x + dx, start.y + dy, start.w, start.h).clamped(w, h);
    }
    let (move_l, move_t, move_r, move_b) = grip.edges();
    let (mut l, mut t, mut r, mut b) = (start.x, start.y, start.right(), start.bottom());
    if move_l {
        l += dx;
    }
    if move_t {
        t += dy;
    }
    if move_r {
        r += dx;
    }
    if move_b {
        b += dy;
    }
    let (l, r) = (l.clamp(0.0, w.max(0.0)), r.clamp(0.0, w.max(0.0)));
    let (t, b) = (t.clamp(0.0, h.max(0.0)), b.clamp(0.0, h.max(0.0)));
    let (l, r) = (l.min(r), l.max(r));
    let (t, b) = (t.min(b), t.max(b));
    Rect::new(l, t, r - l, b - t)
}

/// A drag of the crop box under way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CropDrag {
    grip: Grip,
    press: (f64, f64),
    start: Rect,
    before: Rect,
}

impl CropDrag {
    /// The button went down at `p` (mm) on the preview whose crop box is `crop`.
    #[must_use]
    pub fn press(crop: Rect, p: (f64, f64), grab: (f64, f64), bed: (f64, f64)) -> Self {
        let p = (
            p.0.clamp(0.0, bed.0.max(0.0)),
            p.1.clamp(0.0, bed.1.max(0.0)),
        );
        let grip = grip_at(crop, p, grab, bed);
        let start = if grip == Grip::New {
            Rect::new(p.0, p.1, 0.0, 0.0)
        } else {
            crop
        };
        Self {
            grip,
            press: p,
            start,
            before: crop,
        }
    }

    /// The box with the mouse at `p` (mm).
    #[must_use]
    pub fn at(&self, p: (f64, f64), bed: (f64, f64)) -> Rect {
        dragged(
            self.grip,
            self.start,
            p.0 - self.press.0,
            p.1 - self.press.1,
            bed,
        )
    }

    /// The box to keep when the button comes up at `p`: a new box too small to be one (a
    /// click) keeps the box there was.
    #[must_use]
    pub fn release(&self, p: (f64, f64), bed: (f64, f64)) -> Rect {
        let now = self.at(p, bed);
        if self.grip == Grip::New && (now.w < MIN_MM || now.h < MIN_MM) {
            return self.before;
        }
        Rect::new(now.x, now.y, now.w.max(MIN_MM), now.h.max(MIN_MM)).clamped(bed.0, bed.1)
    }
}

/// How the preview is shown (ScanIt's own `PreviewPane.to_display` / `to_bed`): the bed turned
/// by quarter turns clockwise, then mirrored left to right, as the scans will come out. The crop
/// box is kept in bed mm and edited in display mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// The bed's width and height, in mm.
    pub bed: (f64, f64),
    /// Quarter turns clockwise, 0 to 3.
    pub turns: usize,
    /// Mirrored left to right after turning.
    pub mirror: bool,
}

impl Shown {
    /// The shown bed's width and height, in mm.
    #[must_use]
    pub fn size(self) -> (f64, f64) {
        let (w, h) = self.bed;
        if self.turns % 2 == 1 { (h, w) } else { (w, h) }
    }

    /// Where a point of the bed is shown.
    #[must_use]
    pub fn point_to_display(self, x: f64, y: f64) -> (f64, f64) {
        let (bw, bh) = self.bed;
        let (u, v) = match self.turns % 4 {
            1 => (bh - y, x),
            2 => (bw - x, bh - y),
            3 => (y, bw - x),
            _ => (x, y),
        };
        if self.mirror {
            (self.size().0 - u, v)
        } else {
            (u, v)
        }
    }

    /// Which point of the bed is shown at `(u, v)`.
    #[must_use]
    pub fn point_to_bed(self, u: f64, v: f64) -> (f64, f64) {
        let (bw, bh) = self.bed;
        let u = if self.mirror { self.size().0 - u } else { u };
        match self.turns % 4 {
            1 => (v, bh - u),
            2 => (bw - u, bh - v),
            3 => (bw - v, u),
            _ => (u, v),
        }
    }

    fn map(r: Rect, f: impl Fn(f64, f64) -> (f64, f64)) -> Rect {
        let (x1, y1) = f(r.x, r.y);
        let (x2, y2) = f(r.right(), r.bottom());
        Rect::new(x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs())
    }

    /// A box of the bed as it is shown.
    #[must_use]
    pub fn to_display(self, r: Rect) -> Rect {
        Self::map(r, |x, y| self.point_to_display(x, y))
    }

    /// A shown box as a box of the bed.
    #[must_use]
    pub fn to_bed(self, r: Rect) -> Rect {
        Self::map(r, |u, v| self.point_to_bed(u, v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BED: (f64, f64) = (216.0, 297.0);
    const GRAB: (f64, f64) = (2.0, 2.0);

    #[test]
    fn edges_corners_inside_and_outside() {
        let c = Rect::new(50.0, 50.0, 100.0, 100.0);
        assert_eq!(grip_at(c, (50.5, 51.0), GRAB, BED), Grip::TopLeft);
        assert_eq!(grip_at(c, (149.0, 149.0), GRAB, BED), Grip::BottomRight);
        assert_eq!(grip_at(c, (151.0, 50.0), GRAB, BED), Grip::TopRight);
        assert_eq!(grip_at(c, (50.0, 150.0), GRAB, BED), Grip::BottomLeft);
        assert_eq!(grip_at(c, (48.5, 100.0), GRAB, BED), Grip::Left);
        assert_eq!(grip_at(c, (100.0, 151.0), GRAB, BED), Grip::Bottom);
        assert_eq!(grip_at(c, (100.0, 100.0), GRAB, BED), Grip::Move);
        assert_eq!(grip_at(c, (10.0, 100.0), GRAB, BED), Grip::New);
        // a box over the whole bed is drawn anew, not moved
        let whole = Rect::new(0.0, 0.0, BED.0, BED.1);
        assert_eq!(grip_at(whole, (100.0, 100.0), GRAB, BED), Grip::New);
        assert_eq!(Grip::TopRight.pointer(), Pointer::Rising);
    }

    #[test]
    fn moving_stays_on_the_bed_and_edges_cross_over() {
        let c = Rect::new(50.0, 50.0, 100.0, 100.0);
        let moved = dragged(Grip::Move, c, 500.0, -500.0, BED);
        assert_eq!(moved, Rect::new(116.0, 0.0, 100.0, 100.0));
        // the left edge dragged past the right one swaps them
        let crossed = dragged(Grip::Left, c, 120.0, 0.0, BED);
        assert_eq!(crossed, Rect::new(150.0, 50.0, 20.0, 100.0));
        let bigger = dragged(Grip::BottomRight, c, 1000.0, 10.0, BED);
        assert_eq!(bigger, Rect::new(50.0, 50.0, 166.0, 110.0));
    }

    #[test]
    fn a_click_keeps_the_box_and_a_drag_draws_one() {
        let c = Rect::new(50.0, 50.0, 100.0, 100.0);
        let d = CropDrag::press(c, (10.0, 10.0), GRAB, BED);
        assert_eq!(d.release((10.5, 10.5), BED), c);
        assert_eq!(d.release((30.0, 5.0), BED), Rect::new(10.0, 5.0, 20.0, 5.0));
        // beside the bed the press is pulled onto it
        let d = CropDrag::press(c, (-20.0, 400.0), GRAB, BED);
        assert_eq!(d.at((20.0, 280.0), BED), Rect::new(0.0, 280.0, 20.0, 17.0));
    }

    #[test]
    fn shown_turned_and_mirrored_round_trips() {
        let c = Rect::new(10.0, 20.0, 30.0, 40.0);
        for turns in 0..4 {
            for mirror in [false, true] {
                let shown = Shown {
                    bed: BED,
                    turns,
                    mirror,
                };
                let d = shown.to_display(c);
                let back = shown.to_bed(d);
                assert!(
                    (back.x - c.x).abs() < 1e-9 && (back.y - c.y).abs() < 1e-9,
                    "{turns} {mirror}"
                );
                assert!((back.w - c.w).abs() < 1e-9 && (back.h - c.h).abs() < 1e-9);
                let (sw, sh) = shown.size();
                assert!(d.right() <= sw + 1e-9 && d.bottom() <= sh + 1e-9);
            }
        }
        // a quarter turn right: the bed's top left corner goes to the top right
        let right = Shown {
            bed: BED,
            turns: 1,
            mirror: false,
        };
        assert_eq!(right.size(), (297.0, 216.0));
        assert_eq!(right.point_to_display(0.0, 0.0), (297.0, 0.0));
        assert_eq!(right.to_display(c), Rect::new(237.0, 10.0, 40.0, 30.0));
        // mirrored only: left and right swap
        let flipped = Shown {
            bed: BED,
            turns: 0,
            mirror: true,
        };
        assert_eq!(flipped.to_display(c), Rect::new(176.0, 20.0, 30.0, 40.0));
    }
}
