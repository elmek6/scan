//! The demo scanner's test sheet (`fake.render_sheet` in Python): slightly yellow paper, a
//! colour photo, colour bars, a gray step wedge and lines of fake "text", so the program and
//! its tests work without hardware.

use scanplus_core::model::{MM_PER_INCH, Rect};

use crate::image::{ColorSpace, Picture};

const PAPER: [f32; 3] = [236.0, 230.0, 205.0];
const PHOTO: Rect = Rect {
    x: 20.0,
    y: 25.0,
    w: 100.0,
    h: 70.0,
};
const BARS: Rect = Rect {
    x: 135.0,
    y: 25.0,
    w: 60.0,
    h: 70.0,
};
const WEDGE: Rect = Rect {
    x: 20.0,
    y: 110.0,
    w: 175.0,
    h: 20.0,
};
const TEXT: Rect = Rect {
    x: 20.0,
    y: 145.0,
    w: 175.0,
    h: 120.0,
};
const BAR_COLORS: [[f32; 3]; 6] = [
    [230.0, 30.0, 30.0],
    [30.0, 170.0, 40.0],
    [30.0, 50.0, 210.0],
    [240.0, 220.0, 30.0],
    [30.0, 200.0, 220.0],
    [200.0, 40.0, 190.0],
];

fn inside(x: f32, y: f32, r: Rect) -> bool {
    let (rx, ry, rw, rh) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

/// RGB pixels (`rows * width * 3`, row-major) of the test sheet inside `area` at `dpi`, from
/// `top_row` for up to `rows` rows (fewer, at the bottom of `area`).
#[must_use]
pub fn render_sheet(area: Rect, dpi: u32, top_row: i64, rows: i64) -> Picture {
    let (left, top, width, height) = area.to_pixels(f64::from(dpi));
    let rows = rows.min(height - top_row).max(0);
    let k = (MM_PER_INCH / f64::from(dpi)) as f32;
    let mut data = vec![0u8; (width * rows) as usize * 3];

    for row in 0..rows {
        let y = (top + top_row + row) as f32 + 0.5;
        let ym = y * k;
        for col in 0..width {
            let x = (left + col) as f32 + 0.5;
            let xm = x * k;
            let mut rgb = PAPER;

            if inside(xm, ym, PHOTO) {
                let u = (xm - PHOTO.x as f32) / PHOTO.w as f32;
                let v = (ym - PHOTO.y as f32) / PHOTO.h as f32;
                let hill = v > 0.55 + 0.15 * (u * 6.0).sin();
                if hill {
                    rgb = [40.0 + 60.0 * u, 120.0 + 50.0 * v, 30.0];
                } else {
                    let sun = ((u - 0.75) * PHOTO.w as f32).powi(2)
                        + ((v - 0.25) * PHOTO.h as f32).powi(2)
                        < 100.0;
                    rgb = if sun {
                        [250.0, 250.0, 250.0]
                    } else {
                        [60.0 + 120.0 * v, 110.0 + 100.0 * v, 220.0 - 40.0 * u]
                    };
                }
            } else if inside(xm, ym, BARS) {
                let bar = (((xm - BARS.x as f32) / BARS.w as f32 * BAR_COLORS.len() as f32)
                    as usize)
                    .min(BAR_COLORS.len() - 1);
                rgb = BAR_COLORS[bar];
            } else if inside(xm, ym, WEDGE) {
                let step = (((xm - WEDGE.x as f32) / WEDGE.w as f32 * 11.0) as i32).clamp(0, 10);
                let shade = 255.0 - f32::from(step as i16) * 25.5;
                rgb = [shade, shade, shade];
            } else if inside(xm, ym, TEXT) {
                let ty = ym - TEXT.y as f32;
                let tx = xm - TEXT.x as f32;
                let line = ty.rem_euclid(8.0) < 3.0;
                let col_hash = ((tx * 0.37) as i64).wrapping_mul(7919)
                    + ((ty / 8.0) as i64).wrapping_mul(104_729);
                let textured = col_hash.rem_euclid(11) > 1;
                let ragged = tx
                    < TEXT.w as f32
                        * (0.7 + 0.3 * f32::from((((ty / 8.0) as i64).rem_euclid(3) > 0) as u8));
                if line && textured && ragged {
                    rgb = [25.0, 25.0, 30.0];
                }
            }

            let i = (row as usize * width as usize + col as usize) * 3;
            data[i] = rgb[0].round().clamp(0.0, 255.0) as u8;
            data[i + 1] = rgb[1].round().clamp(0.0, 255.0) as u8;
            data[i + 2] = rgb[2].round().clamp(0.0, 255.0) as u8;
        }
    }

    Picture {
        width: width as u32,
        height: rows as u32,
        space: ColorSpace::Rgb,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BED: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 216.0,
        h: 297.0,
    };

    #[test]
    fn sheet_has_expected_size() {
        let sheet = render_sheet(BED, 75, 0, 10_000);
        let (_, _, w, h) = BED.to_pixels(75.0);
        assert_eq!((sheet.width, sheet.height), (w as u32, h as u32));
    }

    #[test]
    fn paper_color_outside_any_feature() {
        let sheet = render_sheet(BED, 75, 0, 1);
        assert_eq!(&sheet.data[0..3], &[236, 230, 205]);
    }

    #[test]
    fn partial_strip_is_clamped_to_remaining_rows() {
        let sheet = render_sheet(BED, 75, 0, 1);
        assert_eq!(sheet.height, 1);
    }
}
