//! Drawing the measuring rulers into a picture, as they are saved (ScanIt's own
//! `scan_pane.draw_ruler` / `burn_rulers`), and the few marks the view lays over a scan (a line
//! being drawn, a ruler's end points). ScanIt draws with Qt's painter; this is a small
//! rasteriser of its own (convex shapes, two-by-two samples a pixel), so the marks sit on the
//! same spots with the same sizes and colours, but the bytes are not Qt's (`ASAMALAR.md` >
//! Açık kalemler). The cm numbers are drawn as seven-segment figures.

use scanplus_core::rulers::{Ruler, band_px};

use crate::image::{ColorSpace, Picture};

/// An RGB colour.
pub type Rgb = [u8; 3];

/// The band's outline.
const EDGE: Rgb = [70, 60, 40];
/// The band's paper.
const PAPER: Rgb = [250, 244, 222];
/// How much of the paper covers the picture under it (Qt's alpha 225 of 255).
const PAPER_ALPHA: f64 = 225.0 / 255.0;
/// The marks and numbers.
const INK: Rgb = [20, 20, 20];

/// A point in picture pixels.
type Point = (f64, f64);

/// An RGB canvas the shapes are drawn on.
struct Canvas<'a> {
    width: usize,
    height: usize,
    data: &'a mut [u8],
}

impl Canvas<'_> {
    /// Fills a convex polygon (its corners in order, either way round) with `color`, covering
    /// what lies under it by `alpha`; pixels the edge cuts are covered in part.
    fn fill_convex(&mut self, corners: &[Point], color: Rgb, alpha: f64) {
        if corners.len() < 3 || !corners.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
            return;
        }
        let top = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let bottom = corners
            .iter()
            .map(|p| p.1)
            .fold(f64::NEG_INFINITY, f64::max);
        let y0 = top.floor().max(0.0) as usize;
        let y1 = (bottom.ceil().max(0.0) as usize).min(self.height);
        let mut counts = vec![0u8; self.width];
        for y in y0..y1 {
            let mut touched: Option<(usize, usize)> = None;
            for sub in [0.25, 0.75] {
                let Some((left, right)) = span(corners, y as f64 + sub) else {
                    continue;
                };
                let from = (left - 0.75).ceil().max(0.0) as usize;
                let to = ((right - 0.25).floor() + 1.0).max(0.0) as usize;
                let to = to.min(self.width);
                for x in from..to {
                    let mut n = 0;
                    for sx in [0.25, 0.75] {
                        let at = x as f64 + sx;
                        if at >= left && at <= right {
                            n += 1;
                        }
                    }
                    if let Some(c) = counts.get_mut(x) {
                        *c += n;
                    }
                }
                if from < to {
                    touched = Some(touched.map_or((from, to), |(a, b)| (a.min(from), b.max(to))));
                }
            }
            let Some((from, to)) = touched else {
                continue;
            };
            for x in from..to {
                let n = counts.get(x).copied().unwrap_or(0);
                if let Some(c) = counts.get_mut(x) {
                    *c = 0;
                }
                if n == 0 {
                    continue;
                }
                let cover = alpha * f64::from(n) / 4.0;
                let i = (y * self.width + x) * 3;
                if let Some(px) = self.data.get_mut(i..i + 3) {
                    for (v, c) in px.iter_mut().zip(color) {
                        let mixed = f64::from(*v) * (1.0 - cover) + f64::from(c) * cover;
                        *v = mixed.round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }

    /// A straight line `width` wide from `a` to `b`.
    fn line(&mut self, a: Point, b: Point, width: f64, color: Rgb) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            return;
        }
        let half = width.max(1.0) / 2.0;
        let (nx, ny) = (-dy / length * half, dx / length * half);
        self.fill_convex(
            &[
                (a.0 + nx, a.1 + ny),
                (b.0 + nx, b.1 + ny),
                (b.0 - nx, b.1 - ny),
                (a.0 - nx, a.1 - ny),
            ],
            color,
            1.0,
        );
    }

    /// A filled circle.
    fn disc(&mut self, centre: Point, radius: f64, color: Rgb) {
        let corners: Vec<Point> = (0..24)
            .map(|i| {
                let t = f64::from(i) / 24.0 * std::f64::consts::TAU;
                (centre.0 + radius * t.cos(), centre.1 + radius * t.sin())
            })
            .collect();
        self.fill_convex(&corners, color, 1.0);
    }
}

/// Where the horizontal line at `y` enters and leaves a convex polygon.
fn span(corners: &[Point], y: f64) -> Option<(f64, f64)> {
    let mut left = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    for (i, a) in corners.iter().enumerate() {
        let b = corners.get((i + 1) % corners.len())?;
        let (lo, hi) = if a.1 <= b.1 { (a, b) } else { (b, a) };
        if y < lo.1 || y > hi.1 || (hi.1 - lo.1).abs() < 1e-12 {
            continue;
        }
        let x = lo.0 + (y - lo.1) / (hi.1 - lo.1) * (hi.0 - lo.0);
        left = left.min(x);
        right = right.max(x);
    }
    (left <= right).then_some((left, right))
}

/// The seven segments of a figure (top, upper right, lower right, bottom, lower left, upper
/// left, middle), on for each of 0 .. 9.
const SEGMENTS: [[bool; 7]; 10] = [
    [true, true, true, true, true, true, false],
    [false, true, true, false, false, false, false],
    [true, true, false, true, true, false, true],
    [true, true, true, true, false, false, true],
    [false, true, true, false, false, true, true],
    [true, false, true, true, false, true, true],
    [true, false, true, true, true, true, true],
    [true, true, true, false, false, false, false],
    [true, true, true, true, true, true, true],
    [true, true, true, true, false, true, true],
];

/// Where a figure `h` tall is drawn, each segment as two points in its own box (top left at
/// the origin, `0.55 h` wide).
fn segment_ends(h: f64) -> [(Point, Point); 7] {
    let w = h * 0.55;
    let m = h / 2.0;
    [
        ((0.0, 0.0), (w, 0.0)),
        ((w, 0.0), (w, m)),
        ((w, m), (w, h)),
        ((0.0, h), (w, h)),
        ((0.0, m), (0.0, h)),
        ((0.0, 0.0), (0.0, m)),
        ((0.0, m), (w, m)),
    ]
}

/// Draws one ruler: the measured line is the top edge of the band, mm marks hang from it and
/// the cm numbers sit below them (ScanIt's own `draw_ruler`).
fn draw_ruler(canvas: &mut Canvas<'_>, r: &Ruler, px_per_mm: f64) {
    let length = r.length_px();
    if length < 1.0 || !px_per_mm.is_finite() || px_per_mm <= 0.0 {
        return;
    }
    let band = band_px(length, px_per_mm);
    let (ux, uy) = ((r.x2 - r.x1) / length, (r.y2 - r.y1) / length);
    // the band lies on the left of the direction of travel, as Qt's rotated painter has it
    let (vx, vy) = (-uy, ux);
    let at = |along: f64, across: f64| -> Point {
        (
            r.x1 + ux * along + vx * across,
            r.y1 + uy * along + vy * across,
        )
    };
    canvas.fill_convex(
        &[
            at(0.0, 0.0),
            at(length, 0.0),
            at(length, band),
            at(0.0, band),
        ],
        PAPER,
        PAPER_ALPHA,
    );
    let edge = (px_per_mm * 0.12).max(1.0);
    for (a, b) in [
        (at(0.0, 0.0), at(length, 0.0)),
        (at(length, 0.0), at(length, band)),
        (at(length, band), at(0.0, band)),
        (at(0.0, band), at(0.0, 0.0)),
    ] {
        canvas.line(a, b, edge, EDGE);
    }
    let pen = (px_per_mm * 0.08).max(1.0);
    let figure_h = (band * 0.28).round().max(6.0) * 0.72;
    let total = length / px_per_mm;
    // no more marks than a picture can sensibly hold
    let count = (total.floor() as i64).clamp(0, 100_000);
    for mm in 0..=count {
        let x = mm as f64 * px_per_mm;
        let size = band
            * if mm % 10 == 0 {
                0.5
            } else if mm % 5 == 0 {
                0.36
            } else {
                0.22
            };
        canvas.line(at(x, 0.0), at(x, size), pen, INK);
        if mm % 10 == 0 {
            let text = (mm / 10).to_string();
            let advance = figure_h * 0.55 + figure_h * 0.25;
            let width = advance * text.len() as f64 - figure_h * 0.25;
            let baseline = band * 0.88;
            for (i, ch) in text.bytes().enumerate() {
                let Some(on) = SEGMENTS.get(usize::from(ch.wrapping_sub(b'0'))) else {
                    continue;
                };
                let left = x - width / 2.0 + advance * i as f64;
                let top = baseline - figure_h;
                for (lit, (a, b)) in on.iter().zip(segment_ends(figure_h)) {
                    if *lit {
                        canvas.line(
                            at(left + a.0, top + a.1),
                            at(left + b.0, top + b.1),
                            (figure_h * 0.12).max(1.0),
                            INK,
                        );
                    }
                }
            }
        }
    }
}

/// Runs `paint` on an RGB copy of `picture`, then gives the copy back in the picture's own kind
/// (grey stays grey; a one-bit picture comes back grey, as ScanIt's does).
fn on_rgb(picture: &Picture, paint: impl FnOnce(&mut Canvas<'_>)) -> Picture {
    let mut rgb = picture.to_rgb();
    let mut canvas = Canvas {
        width: rgb.width as usize,
        height: rgb.height as usize,
        data: &mut rgb.data,
    };
    paint(&mut canvas);
    match picture.space {
        ColorSpace::Rgb => rgb,
        ColorSpace::Gray | ColorSpace::Bilevel => rgb.to_gray(),
    }
}

/// The picture with its rulers drawn in (each with its own calibration), as they will be in
/// the saved file. `dpi` is the picture's resolution.
#[must_use]
pub fn burn_rulers(picture: &Picture, rulers: &[Ruler], dpi: f64) -> Picture {
    if rulers.is_empty() {
        return picture.clone();
    }
    on_rgb(picture, |canvas| {
        for r in rulers {
            draw_ruler(canvas, r, r.px_per_mm(dpi));
        }
    })
}

/// A mark the view lays over a scan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    /// A line being drawn (to straighten or resize by): white under red, end points green and
    /// red.
    Line(Ruler),
    /// The chosen ruler: its measured line dashed blue, its end points green and red.
    Chosen(Ruler),
}

/// `picture` with the view's marks laid over it; `scale` makes the marks' sizes the same on
/// screen whatever the picture's size (screen pixels per picture pixel).
#[must_use]
pub fn draw_marks(picture: &Picture, marks: &[Mark], scale: f64) -> Picture {
    if marks.is_empty() {
        return picture.clone();
    }
    let s = if scale.is_finite() && scale > 0.0 {
        1.0 / scale
    } else {
        1.0
    };
    on_rgb(picture, |canvas| {
        for mark in marks {
            let (r, under, over) = match mark {
                Mark::Line(r) => (r, Some(([255, 255, 255], 4.0)), ([215, 50, 40], 2.0)),
                Mark::Chosen(r) => (r, None, ([0, 120, 215], 2.0)),
            };
            let (a, b) = ((r.x1, r.y1), (r.x2, r.y2));
            if let Some((color, width)) = under {
                canvas.line(a, b, width * s, color);
            }
            canvas.line(a, b, over.1 * s, over.0);
            for (point, color) in [(a, [40, 170, 60]), (b, [215, 50, 40])] {
                canvas.disc(point, 7.0 * s, [255, 255, 255]);
                canvas.disc(point, 5.0 * s, color);
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(w: u32, h: u32) -> Picture {
        Picture::filled(w, h, ColorSpace::Rgb, &[255, 255, 255])
    }

    fn at(p: &Picture, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * p.width + x) * 3) as usize;
        [p.data[i], p.data[i + 1], p.data[i + 2]]
    }

    #[test]
    fn no_rulers_leave_the_picture_as_it_is() {
        let p = white(10, 10);
        assert_eq!(burn_rulers(&p, &[], 300.0), p);
    }

    #[test]
    fn a_level_ruler_lays_its_band_below_the_line_and_marks_its_ends() {
        // 300 dpi: 11.8 px per mm; 50 mm long; the band (an eighth of it: 74 px) lies below the line
        let p = white(700, 300);
        let r = Ruler::new(50.0, 50.0, 50.0 + 50.0 * 300.0 / 25.4, 50.0);
        let out = burn_rulers(&p, &[r], 300.0);
        // inside the band, away from marks: the paper colour over white
        let paper = at(&out, 300, 110);
        assert_ne!(paper, [255, 255, 255]);
        assert!(paper[2] < paper[0], "the paper is a warm tint: {paper:?}");
        // above the line nothing changes
        assert_eq!(at(&out, 300, 30), [255, 255, 255]);
        // the 0 mark at the start is dark ink
        let mark = at(&out, 50, 55);
        assert!(mark[0] < 120, "{mark:?}");
    }

    #[test]
    fn a_gray_picture_stays_gray_and_a_huge_ruler_does_not_hang() {
        let p = Picture::filled(40, 40, ColorSpace::Gray, &[200]);
        let r = Ruler::new(0.0, 0.0, 1e7, 1e7);
        let out = burn_rulers(&p, &[r], 300.0);
        assert_eq!(out.space, ColorSpace::Gray);
        assert_eq!((out.width, out.height), (40, 40));
        let nan = Ruler::new(f64::NAN, 0.0, 10.0, 10.0);
        assert_eq!(burn_rulers(&p, &[nan], 300.0).width, 40);
    }

    #[test]
    fn marks_draw_coloured_end_points() {
        let p = white(100, 100);
        let out = draw_marks(&p, &[Mark::Line(Ruler::new(20.0, 20.0, 80.0, 80.0))], 1.0);
        assert_eq!(at(&out, 20, 20), [40, 170, 60]);
        assert_eq!(at(&out, 80, 80), [215, 50, 40]);
    }
}
