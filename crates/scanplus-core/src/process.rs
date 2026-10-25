//! Corrections applied to a scanned image after it comes off the scanner (like VueScan's Filter
//! and Color tabs): the parts that need no picture. The picture-processing algorithms
//! themselves live in `scanplus-raster`, which depends on this module for its types.

use crate::model::ColorMode;
use crate::rulers::Turn;

/// A whole-turn rotation applied before fine rotation and mirroring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Rotation {
    /// No rotation.
    #[default]
    None,
    /// 90° clockwise.
    Right,
    /// 180°.
    Half,
    /// 90° counter-clockwise.
    Left,
}

impl Rotation {
    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Right => "Right",
            Self::Half => "180 degrees",
            Self::Left => "Left",
        }
    }
}

/// [`Rotation`] values in clockwise order, used to step from one to the next.
pub const CLOCKWISE: [Rotation; 4] = [
    Rotation::None,
    Rotation::Right,
    Rotation::Half,
    Rotation::Left,
];

fn clockwise_index(rotation: Rotation) -> usize {
    CLOCKWISE.iter().position(|r| *r == rotation).unwrap_or(0)
}

/// The rotation that turns the finished picture (rotated, then mirrored) a further 90°
/// clockwise. Mirroring comes last, so on a mirrored picture the rotation itself goes the other
/// way.
#[must_use]
pub fn turned_right(rotation: Rotation, mirror: bool) -> Rotation {
    let step: i32 = if mirror { -1 } else { 1 };
    let index = clockwise_index(rotation) as i32;
    CLOCKWISE[(index + step).rem_euclid(4) as usize]
}

/// Rotation and mirroring that flip the finished picture top to bottom: an up-down flip is a
/// left-right flip turned half way round.
#[must_use]
pub fn flipped_upside_down(rotation: Rotation, mirror: bool) -> (Rotation, bool) {
    let index = clockwise_index(rotation);
    (CLOCKWISE[(index + 2) % 4], !mirror)
}

/// Like [`turned_right`], 90° counter-clockwise.
#[must_use]
pub fn turned_left(rotation: Rotation, mirror: bool) -> Rotation {
    turned_right(turned_right(turned_right(rotation, mirror), mirror), mirror)
}

/// Rotation and mirroring of a picture after turning or flipping the finished picture.
#[must_use]
pub fn oriented(turn: Turn, rotation: Rotation, mirror: bool) -> (Rotation, bool) {
    match turn {
        Turn::Right => (turned_right(rotation, mirror), mirror),
        Turn::Left => (turned_left(rotation, mirror), mirror),
        Turn::Flip => (rotation, !mirror),
        Turn::FlipDown => flipped_upside_down(rotation, mirror),
    }
}

/// How the colour of a picture is balanced before other corrections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorBalance {
    /// No balancing.
    #[default]
    None,
    /// Stretch each channel on its own: removes the tint of yellowed paper.
    Neutral,
    /// Make the brightest area pure white without changing contrast.
    White,
}

impl ColorBalance {
    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Neutral => "Neutral",
            Self::White => "White balance",
        }
    }
}

/// How much a picture is sharpened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Sharpen {
    /// No sharpening.
    #[default]
    None,
    /// A light unsharp mask.
    Light,
    /// A strong unsharp mask.
    Strong,
}

impl Sharpen {
    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Light => "Light",
            Self::Strong => "Strong",
        }
    }
}

/// All corrections applied to one scanned image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adjustments {
    /// Target colour mode.
    pub mode: ColorMode,
    /// Stretch brightness to use the full range automatically.
    pub auto_levels: bool,
    /// Percent of pixels made pure black by auto levels.
    pub black_clip: f64,
    /// Percent of pixels made pure white by auto levels.
    pub white_clip: f64,
    /// Colour balance correction.
    pub balance: ColorBalance,
    /// Brightness, -100 .. 100.
    pub brightness: i32,
    /// Contrast, -100 .. 100.
    pub contrast: i32,
    /// Gamma; above 1.0 lightens midtones.
    pub gamma: f64,
    /// Soften printed dot patterns (magazines).
    pub descreen: bool,
    /// Sharpening strength.
    pub sharpen: Sharpen,
    /// Black and white: lighter pixels than this become white.
    pub threshold: u8,
    /// Whole-turn rotation.
    pub rotation: Rotation,
    /// Mirror left to right.
    pub mirror: bool,
    /// Negative to positive.
    pub invert: bool,
    /// Fine rotation in degrees, clockwise, applied after rotation and mirror.
    pub angle: f64,
}

impl Default for Adjustments {
    fn default() -> Self {
        Self {
            mode: ColorMode::Color,
            auto_levels: false,
            black_clip: 0.5,
            white_clip: 0.5,
            balance: ColorBalance::None,
            brightness: 0,
            contrast: 0,
            gamma: 1.0,
            descreen: false,
            sharpen: Sharpen::None,
            threshold: 128,
            rotation: Rotation::None,
            mirror: false,
            invert: false,
            angle: 0.0,
        }
    }
}

/// The size of a `w` x `h` picture turned by `angle` degrees: it grows to hold the whole of it.
#[must_use]
pub fn angled_size(w: u32, h: u32, angle: f64) -> (u32, u32) {
    if angle == 0.0 {
        return (w, h);
    }
    let (w, h) = (f64::from(w), f64::from(h));
    let (c, s) = (
        angle.to_radians().cos().abs(),
        angle.to_radians().sin().abs(),
    );
    let nw = (w * c + h * s - 1e-6).ceil().max(1.0);
    let nh = (w * s + h * c - 1e-6).ceil().max(1.0);
    (nw as u32, nh as u32)
}

/// Where a point of a `w` x `h` picture lands once the picture is turned by `angle` degrees
/// clockwise (see [`angled_size`]).
#[must_use]
pub fn angled_point(x: f64, y: f64, w: u32, h: u32, angle: f64) -> (f64, f64) {
    let (nw, nh) = angled_size(w, h, angle);
    let (c, s) = (angle.to_radians().cos(), angle.to_radians().sin());
    let (dx, dy) = (x - f64::from(w) / 2.0, y - f64::from(h) / 2.0);
    (
        f64::from(nw) / 2.0 + dx * c - dy * s,
        f64::from(nh) / 2.0 + dx * s + dy * c,
    )
}

/// The inverse of [`angled_point`]: a point of the turned picture on the `w` x `h` picture.
#[must_use]
pub fn unangled_point(x: f64, y: f64, w: u32, h: u32, angle: f64) -> (f64, f64) {
    let (nw, nh) = angled_size(w, h, angle);
    let (c, s) = (angle.to_radians().cos(), angle.to_radians().sin());
    let (dx, dy) = (x - f64::from(nw) / 2.0, y - f64::from(nh) / 2.0);
    (
        f64::from(w) / 2.0 + dx * c + dy * s,
        f64::from(h) / 2.0 - dx * s + dy * c,
    )
}

/// `point(x, y) -> (x, y)`: moves a point of a `w` x `h` picture turned by `old` degrees to the
/// same spot of the picture turned by `new` degrees (for the rulers on it).
pub fn reangled(w: u32, h: u32, old: f64, new: f64) -> impl Fn(f64, f64) -> (f64, f64) {
    move |x, y| {
        let (ux, uy) = unangled_point(x, y, w, h, old);
        angled_point(ux, uy, w, h, new)
    }
}

/// The same angle within -180 .. 180 degrees.
#[must_use]
pub fn normal_angle(angle: f64) -> f64 {
    let a = angle.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}

/// How far to turn the picture clockwise (degrees) so a line pointing at `line_angle` points at
/// `target` (both counter-clockwise from pointing right, as [`crate::rulers::Ruler::angle`]).
#[must_use]
pub fn turn_to(line_angle: f64, target: f64) -> f64 {
    normal_angle(line_angle - target)
}

fn round_u8(value: f64) -> u8 {
    value.round_ties_even().clamp(0.0, 255.0) as u8
}

/// One lookup table for brightness, contrast (around mid gray) and gamma.
#[must_use]
pub fn tone_curve(brightness: i32, contrast: i32, gamma: f64) -> [u8; 256] {
    let contrast_f = f64::from(contrast);
    let c = if contrast <= 0 {
        (100.0 + contrast_f) / 100.0
    } else {
        100.0 / (100.0 - contrast_f).max(1.0)
    };
    let b = f64::from(brightness) * 255.0 / 200.0;
    let g = 1.0 / gamma.max(0.05);
    let mut lut = [0u8; 256];
    for (v, slot) in lut.iter_mut().enumerate() {
        let x = (f64::from(v as u32) / 255.0).powf(g) * 255.0;
        let x = (x - 127.5) * c + 127.5 + b;
        *slot = round_u8(x);
    }
    lut
}

/// Black and white points of a brightness histogram for auto levels.
#[must_use]
pub fn clip_points(hist: &[u64; 256], black_pct: f64, white_pct: f64) -> (u8, u8) {
    let total: u64 = hist.iter().sum();
    let lo_limit = total as f64 * black_pct / 100.0;
    let hi_limit = total as f64 * white_pct / 100.0;
    let mut lo = 0u8;
    let mut acc = 0u64;
    for (i, n) in hist.iter().enumerate() {
        acc += n;
        if acc as f64 > lo_limit {
            lo = i as u8;
            break;
        }
    }
    let mut hi = 255u8;
    let mut acc = 0u64;
    for i in (0..=255usize).rev() {
        acc += hist[i];
        if acc as f64 > hi_limit {
            hi = i as u8;
            break;
        }
    }
    if hi <= lo { (0, 255) } else { (lo, hi) }
}

/// The lookup table that stretches `lo .. hi` to `0 .. 255`.
#[must_use]
pub fn stretch(lo: u8, hi: u8) -> [u8; 256] {
    let (lo_i, hi_i) = (i32::from(lo), i32::from(hi));
    let span = f64::from((hi_i - lo_i).max(1));
    let mut lut = [0u8; 256];
    for (v, slot) in lut.iter_mut().enumerate() {
        let x = f64::from(v as i32 - lo_i) * 255.0 / span;
        *slot = round_u8(x);
    }
    lut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_curve_identity_and_direction() {
        let identity: Vec<u8> = (0..=255).collect();
        assert_eq!(tone_curve(0, 0, 1.0).to_vec(), identity);
        assert!(tone_curve(50, 0, 1.0)[100] > 100);
        assert!(tone_curve(0, 50, 1.0)[50] < 50);
        assert!(tone_curve(0, 50, 1.0)[200] > 200);
        assert!(tone_curve(0, 0, 2.0)[64] > 64);
    }

    #[test]
    fn turned_right_cycles_through_rotations() {
        assert_eq!(turned_right(Rotation::None, false), Rotation::Right);
        assert_eq!(turned_right(Rotation::Left, false), Rotation::None);
        assert_eq!(turned_right(Rotation::None, true), Rotation::Left);
    }

    #[test]
    fn fine_turn_moves_points_and_lines() {
        let (w, h) = (300u32, 200u32);
        let (ux, uy) = unangled_point(40.0, 70.0, w, h, 12.0);
        let (x, y) = angled_point(ux, uy, w, h, 12.0);
        assert!((x - 40.0).abs() < 1e-9 && (y - 70.0).abs() < 1e-9);
        assert_eq!(normal_angle(270.0), -90.0);
        assert_eq!(normal_angle(-190.0), 170.0);
    }

    #[test]
    fn angled_size_matches_expected() {
        assert_eq!(angled_size(200, 100, 30.0), (224, 187));
        assert_eq!(angled_size(200, 100, 90.0), (100, 200));
        assert_eq!(angled_size(200, 100, 0.0), (200, 100));
    }
}
