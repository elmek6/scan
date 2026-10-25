//! Measuring rulers the user draws on a scan: a straight line from a start to an end point, shown
//! as a ruler with mm marks and burnt into the saved file.
//!
//! Points are in pixels of the finished scan (after rotation and mirroring), so a ruler stays on
//! the same spot of the picture; turning or flipping the scan turns its rulers with it. Each
//! ruler keeps its own calibration: changing one never changes the others.

use crate::model::MM_PER_INCH;

/// Rulers shorter than this are not made.
pub const MIN_LENGTH_MM: f64 = 10.0;

/// A way to turn or flip a finished picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Turn {
    /// 90° clockwise.
    Right,
    /// 90° counter-clockwise.
    Left,
    /// Mirror left to right.
    Flip,
    /// Mirror top to bottom.
    FlipDown,
}

impl Turn {
    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Right => "Rotate Right",
            Self::Left => "Rotate Left",
            Self::Flip => "Flip",
            Self::FlipDown => "Flip Upside Down",
        }
    }
}

/// What a ruler's scale came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RulerKind {
    /// Measures at the scan resolution (100%).
    Plain,
    /// The Percentage of File > Settings.
    Override,
    /// A Percentage typed for this ruler.
    Percent,
}

/// A measuring ruler drawn from a start to an end point, in picture pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ruler {
    /// Start point, x in pixels.
    pub x1: f64,
    /// Start point, y in pixels.
    pub y1: f64,
    /// End point, x in pixels.
    pub x2: f64,
    /// End point, y in pixels.
    pub y2: f64,
    /// Calibration: picture mm per real mm (Percentage / 100).
    pub scale: f64,
    /// Where the scale came from.
    pub kind: RulerKind,
}

impl Ruler {
    /// A plain ruler (scale 1.0) between two points.
    #[must_use]
    pub fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self {
            x1,
            y1,
            x2,
            y2,
            scale: 1.0,
            kind: RulerKind::Plain,
        }
    }

    /// What kind of ruler it is, shown on it.
    #[must_use]
    pub fn label(self) -> String {
        match self.kind {
            RulerKind::Plain => "Ruler".to_owned(),
            RulerKind::Override => format!("Ruler (override) {:.2} %", self.scale * 100.0),
            RulerKind::Percent => format!("{:.2} %", self.scale * 100.0),
        }
    }

    /// This ruler with a new calibration.
    #[must_use]
    pub fn calibrated(self, scale: f64, kind: RulerKind) -> Self {
        Self {
            scale,
            kind,
            ..self
        }
    }

    /// Picture pixels per real mm.
    #[must_use]
    pub fn px_per_mm(self, dpi: f64) -> f64 {
        dpi / MM_PER_INCH * self.scale
    }

    /// Its length on the picture, in pixels.
    #[must_use]
    pub fn length_px(self) -> f64 {
        (self.x2 - self.x1).hypot(self.y2 - self.y1)
    }

    /// The real length, with the ruler's calibration.
    #[must_use]
    pub fn length_mm(self, dpi: f64) -> f64 {
        self.length_px() / self.px_per_mm(dpi)
    }

    /// This ruler moved by `(dx, dy)`.
    #[must_use]
    pub fn moved(self, dx: f64, dy: f64) -> Self {
        Self {
            x1: self.x1 + dx,
            y1: self.y1 + dy,
            x2: self.x2 + dx,
            y2: self.y2 + dy,
            ..self
        }
    }

    /// This ruler scaled by `k` around the origin.
    #[must_use]
    pub fn scaled(self, k: f64) -> Self {
        Self {
            x1: self.x1 * k,
            y1: self.y1 * k,
            x2: self.x2 * k,
            y2: self.y2 * k,
            ..self
        }
    }

    /// This ruler with both ends moved by `point(x, y) -> (x, y)`.
    #[must_use]
    pub fn mapped(self, point: impl Fn(f64, f64) -> (f64, f64)) -> Self {
        let (x1, y1) = point(self.x1, self.y1);
        let (x2, y2) = point(self.x2, self.y2);
        Self {
            x1,
            y1,
            x2,
            y2,
            ..self
        }
    }

    /// The ruler on a picture of `width` x `height` after the picture is turned or flipped.
    #[must_use]
    pub fn turned(self, turn: Turn, width: f64, height: f64) -> Self {
        self.mapped(|x, y| match turn {
            Turn::Right => (height - y, x),
            Turn::Left => (y, width - x),
            Turn::FlipDown => (x, height - y),
            Turn::Flip => (width - x, y),
        })
    }

    /// Its direction in degrees counter-clockwise from pointing right (as on a protractor: 90
    /// points up), from the start to the end point, 0 .. 360.
    #[must_use]
    pub fn angle(self) -> f64 {
        (self.y1 - self.y2)
            .atan2(self.x2 - self.x1)
            .to_degrees()
            .rem_euclid(360.0)
    }
}

/// How wide a ruler is drawn: about an eighth of its length, between 4 and 12 mm.
#[must_use]
pub fn band_px(length_px: f64, px_per_mm: f64) -> f64 {
    (length_px / 8.0).max(4.0 * px_per_mm).min(12.0 * px_per_mm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruler_geometry_and_turns() {
        let r = Ruler::new(10.0, 20.0, 310.0, 20.0);
        assert!((r.length_mm(300.0) - 25.4).abs() < 1e-9);
        let (w, h) = (400.0, 100.0);
        let right = r.turned(Turn::Right, w, h);
        assert_eq!(
            (right.x1, right.y1, right.x2, right.y2),
            (80.0, 10.0, 80.0, 310.0)
        );
        assert_eq!(right.turned(Turn::Left, h, w), r);
        let flipped = r.turned(Turn::Flip, w, h);
        assert_eq!((flipped.x1, flipped.x2), (390.0, 90.0));
    }

    #[test]
    fn angle_up_is_ninety() {
        assert!((Ruler::new(0.0, 0.0, 0.0, -10.0).angle() - 90.0).abs() < 1e-9);
    }
}
