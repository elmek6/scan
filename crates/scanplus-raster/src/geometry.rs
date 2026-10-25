//! Picture resizing and fine rotation: Pillow's bicubic (`a = -0.5` Keys cubic) and Lanczos
//! (`a = 3`) resampling filters, written out by hand so the pixels match.

use scanplus_core::process::angled_size;

use crate::image::{ColorSpace, Picture};

/// The Keys cubic convolution filter Pillow uses for `BICUBIC` (`a = -0.5`, support 2.0).
fn cubic_weight(x: f64) -> f64 {
    const A: f64 = -0.5;
    let x = x.abs();
    if x < 1.0 {
        ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0
    } else if x < 2.0 {
        (((x - 5.0) * x + 8.0) * x - 4.0) * A
    } else {
        0.0
    }
}

/// The Lanczos windowed-sinc filter Pillow uses for `LANCZOS` (support 3.0).
fn lanczos_weight(x: f64) -> f64 {
    const SUPPORT: f64 = 3.0;
    if x.abs() < 1e-12 {
        return 1.0;
    }
    if x.abs() >= SUPPORT {
        return 0.0;
    }
    let px = std::f64::consts::PI * x;
    SUPPORT * (px).sin() * (px / SUPPORT).sin() / (px * px)
}

/// One output sample's taps into the source axis: `(first source index, weights)`.
struct Taps {
    start: i64,
    weights: Vec<f64>,
}

fn taps_at(center: f64, support: f64, weight: impl Fn(f64) -> f64) -> Taps {
    let start = (center - support + 0.5).floor() as i64;
    let end = (center + support + 0.5).floor() as i64;
    let mut weights: Vec<f64> = (start..end)
        .map(|i| weight(i as f64 + 0.5 - center))
        .collect();
    let sum: f64 = weights.iter().sum();
    if sum.abs() > 1e-12 {
        for w in &mut weights {
            *w /= sum;
        }
    }
    Taps { start, weights }
}

/// The picture turned `angle` degrees clockwise; corners uncovered by the turn are white.
/// Uses bicubic interpolation like Pillow's `angled()`, sampling the fill colour once the
/// mapped source point falls outside the original picture.
#[must_use]
pub fn angled(image: &Picture, angle: f64) -> Picture {
    if angle == 0.0 {
        return image.clone();
    }
    let bilevel = image.space == ColorSpace::Bilevel;
    let working = if bilevel {
        image.to_gray()
    } else {
        image.clone()
    };
    let (w, h) = (working.width, working.height);
    let (nw, nh) = angled_size(w, h, angle);
    let rad = angle.to_radians();
    let (c, s) = (rad.cos(), rad.sin());
    let channels = working.channels();
    let white = vec![255u8; channels];
    let mut data = vec![0u8; nw as usize * nh as usize * channels];

    for oy in 0..nh {
        for ox in 0..nw {
            // Inverse of angled_point: output pixel center -> source coordinate.
            let (dx, dy) = (
                f64::from(ox) + 0.5 - f64::from(nw) / 2.0,
                f64::from(oy) + 0.5 - f64::from(nh) / 2.0,
            );
            let sx = f64::from(w) / 2.0 + dx * c + dy * s;
            let sy = f64::from(h) / 2.0 - dx * s + dy * c;
            let out = (oy as usize * nw as usize + ox as usize) * channels;
            if sx < 0.0 || sx >= f64::from(w) || sy < 0.0 || sy >= f64::from(h) {
                data[out..out + channels].copy_from_slice(&white);
                continue;
            }
            let value = bicubic_sample(&working, sx - 0.5, sy - 0.5);
            data[out..out + channels].copy_from_slice(&value);
        }
    }
    let out = Picture {
        width: nw,
        height: nh,
        space: working.space,
        data,
    };
    if bilevel { out.to_bilevel(128) } else { out }
}

/// A clamped-edge bicubic sample of `image` at continuous coordinate `(x, y)`.
fn bicubic_sample(image: &Picture, x: f64, y: f64) -> Vec<u8> {
    let channels = image.channels();
    let ix = x.floor() as i64;
    let iy = y.floor() as i64;
    let fx = x - x.floor();
    let fy = y - y.floor();
    let wx: [f64; 4] = [
        cubic_weight(fx + 1.0),
        cubic_weight(fx),
        cubic_weight(fx - 1.0),
        cubic_weight(fx - 2.0),
    ];
    let wy: [f64; 4] = [
        cubic_weight(fy + 1.0),
        cubic_weight(fy),
        cubic_weight(fy - 1.0),
        cubic_weight(fy - 2.0),
    ];
    let clamp_x = |v: i64| v.clamp(0, i64::from(image.width) - 1) as u32;
    let clamp_y = |v: i64| v.clamp(0, i64::from(image.height) - 1) as u32;
    (0..channels)
        .map(|c| {
            let mut acc = 0.0;
            for (j, wyj) in wy.iter().enumerate() {
                let sy = clamp_y(iy - 1 + j as i64);
                for (i, wxi) in wx.iter().enumerate() {
                    let sx = clamp_x(ix - 1 + i as i64);
                    let idx = (sy as usize * image.width as usize + sx as usize) * channels + c;
                    acc += f64::from(image.data[idx]) * wxi * wyj;
                }
            }
            acc.round().clamp(0.0, 255.0) as u8
        })
        .collect()
}

/// The picture resized to `(new_width, new_height)` with Pillow's `LANCZOS` filter (separable,
/// horizontal pass then vertical pass, each tap normalised to sum to 1).
#[must_use]
pub fn resized_lanczos(image: &Picture, new_width: u32, new_height: u32) -> Picture {
    let h_pass = resample_axis(image, new_width, Axis::Horizontal);
    resample_axis(&h_pass, new_height, Axis::Vertical)
}

enum Axis {
    Horizontal,
    Vertical,
}

fn resample_axis(image: &Picture, new_len: u32, axis: Axis) -> Picture {
    let channels = image.channels();
    let (old_len, other_len) = match axis {
        Axis::Horizontal => (image.width, image.height),
        Axis::Vertical => (image.height, image.width),
    };
    if new_len == old_len {
        return image.clone();
    }
    let scale = f64::from(old_len) / f64::from(new_len);
    let support = 3.0_f64.max(3.0 * scale);
    let filter_scale = scale.max(1.0);
    let all_taps: Vec<Taps> = (0..new_len)
        .map(|i| {
            let center = (f64::from(i) + 0.5) * scale;
            taps_at(center, support, |d| lanczos_weight(d / filter_scale))
        })
        .collect();

    let (out_w, out_h) = match axis {
        Axis::Horizontal => (new_len, other_len),
        Axis::Vertical => (other_len, new_len),
    };
    let mut data = vec![0u8; out_w as usize * out_h as usize * channels];
    for o in 0..other_len {
        for (i, taps) in all_taps.iter().enumerate() {
            for c in 0..channels {
                let mut acc = 0.0;
                for (k, w) in taps.weights.iter().enumerate() {
                    let idx = (taps.start + k as i64).clamp(0, i64::from(old_len) - 1) as u32;
                    let (sx, sy) = match axis {
                        Axis::Horizontal => (idx, o),
                        Axis::Vertical => (o, idx),
                    };
                    let src = (sy as usize * image.width as usize + sx as usize) * channels + c;
                    acc += f64::from(image.data[src]) * w;
                }
                let (ox, oy) = match axis {
                    Axis::Horizontal => (i as u32, o),
                    Axis::Vertical => (o, i as u32),
                };
                let dst = (oy as usize * out_w as usize + ox as usize) * channels + c;
                data[dst] = acc.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Picture {
        width: out_w,
        height: out_h,
        space: image.space,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angled_zero_is_unchanged() {
        let im = Picture::filled(4, 3, ColorSpace::Gray, &[10]);
        assert_eq!(angled(&im, 0.0), im);
    }

    #[test]
    fn angled_grows_and_fills_corners_white() {
        let im = Picture::filled(20, 10, ColorSpace::Gray, &[0]);
        let turned = angled(&im, 30.0);
        assert_eq!((turned.width, turned.height), angled_size(20, 10, 30.0));
        assert_eq!(turned.data[0], 255); // top-left corner, uncovered
    }

    #[test]
    fn lanczos_resize_keeps_flat_color() {
        let im = Picture::filled(10, 10, ColorSpace::Gray, &[128]);
        let small = resized_lanczos(&im, 4, 4);
        assert!(small.data.iter().all(|&v| (v as i32 - 128).abs() <= 1));
    }

    #[test]
    fn lanczos_resize_changes_size() {
        let im = Picture::filled(8, 8, ColorSpace::Rgb, &[10, 20, 30]);
        let big = resized_lanczos(&im, 16, 20);
        assert_eq!((big.width, big.height), (16, 20));
    }
}
