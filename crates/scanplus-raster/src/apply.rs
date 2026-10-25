//! The correction chain applied to a scanned picture (`process.apply` in Python): colour mode,
//! invert, colour balance, levels/brightness/contrast/gamma, descreen, sharpen, threshold,
//! whole-turn rotation, mirror and fine rotation, in that order.

use scanplus_core::model::ColorMode;
use scanplus_core::process::{
    Adjustments, ColorBalance, Rotation, Sharpen, clip_points, stretch, tone_curve,
};

use crate::filters::{gaussian_blur, unsharp_mask};
use crate::geometry::angled;
use crate::image::{ColorSpace, Picture};

fn identity_lut() -> [u8; 256] {
    let mut lut = [0u8; 256];
    for (v, slot) in lut.iter_mut().enumerate() {
        *slot = v as u8;
    }
    lut
}

fn compose(outer: &[u8; 256], inner: &[u8; 256]) -> [u8; 256] {
    let mut out = [0u8; 256];
    for (v, slot) in out.iter_mut().enumerate() {
        *slot = outer[inner[v] as usize];
    }
    out
}

/// The corrected picture; `image` is left unchanged. Black and white gives a `Bilevel` picture.
#[must_use]
pub fn apply(image: &Picture, adj: &Adjustments) -> Picture {
    let mut im = match image.space {
        ColorSpace::Rgb => image.clone(),
        ColorSpace::Gray | ColorSpace::Bilevel => image.to_gray(),
    };
    if adj.mode != ColorMode::Color && im.space == ColorSpace::Rgb {
        im = im.to_gray();
    }
    if adj.invert {
        im = im.inverted();
    }

    if adj.balance != ColorBalance::None && im.space == ColorSpace::Rgb {
        let hists = im.histograms();
        let luts: Vec<[u8; 256]> = hists
            .iter()
            .map(|h| {
                if adj.balance == ColorBalance::Neutral {
                    let (lo, hi) = clip_points(h, adj.black_clip, adj.white_clip);
                    stretch(lo, hi)
                } else {
                    let (_, hi) = clip_points(h, 0.0, adj.white_clip.max(0.5));
                    stretch(0, hi)
                }
            })
            .collect();
        im = im.with_channel_luts(&luts);
    }

    let mut lut = identity_lut();
    if adj.auto_levels {
        let hist = im.to_gray().histograms()[0];
        let (lo, hi) = clip_points(&hist, adj.black_clip, adj.white_clip);
        lut = stretch(lo, hi);
    }
    if adj.brightness != 0 || adj.contrast != 0 || adj.gamma != 1.0 {
        let curve = tone_curve(adj.brightness, adj.contrast, adj.gamma);
        lut = compose(&curve, &lut);
    }
    if lut != identity_lut() {
        im = im.with_lut(&lut);
    }

    if adj.descreen {
        im = gaussian_blur(&im, 1.2);
    }
    match adj.sharpen {
        Sharpen::None => {}
        Sharpen::Light => im = unsharp_mask(&im, 1.5, 60, 2),
        Sharpen::Strong => im = unsharp_mask(&im, 2.0, 150, 2),
    }

    if adj.mode == ColorMode::BlackWhite {
        im = im.to_bilevel(adj.threshold);
    }

    im = match adj.rotation {
        Rotation::None => im,
        Rotation::Right => im.rotated_cw(),
        Rotation::Half => im.rotated_half(),
        Rotation::Left => im.rotated_ccw(),
    };
    if adj.mirror {
        im = im.flipped_horizontal();
    }
    angled(&im, adj.angle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use scanplus_core::process::Adjustments;

    fn solid(w: u32, h: u32, rgb: [u8; 3]) -> Picture {
        Picture::filled(w, h, ColorSpace::Rgb, &rgb)
    }

    #[test]
    fn identity_adjustments_leave_pixels_unchanged() {
        let im = solid(40, 20, [200, 100, 50]);
        assert_eq!(apply(&im, &Adjustments::default()).data, im.data);
    }

    #[test]
    fn mode_and_rotation_match_python_example() {
        let im = solid(40, 20, [200, 100, 50]);
        assert_eq!(
            apply(
                &im,
                &Adjustments {
                    mode: ColorMode::Gray,
                    ..Adjustments::default()
                }
            )
            .space,
            ColorSpace::Gray
        );
        let bw = apply(
            &im,
            &Adjustments {
                mode: ColorMode::BlackWhite,
                threshold: 100,
                ..Adjustments::default()
            },
        );
        assert_eq!(bw.space, ColorSpace::Bilevel);
        assert_eq!(bw.data[0], 255); // gray 123 >= 100

        let turned = apply(
            &im,
            &Adjustments {
                rotation: Rotation::Right,
                ..Adjustments::default()
            },
        );
        assert_eq!((turned.width, turned.height), (20, 40));

        let inverted = apply(
            &im,
            &Adjustments {
                invert: true,
                ..Adjustments::default()
            },
        );
        assert_eq!(&inverted.data[0..3], &[55, 155, 205]);
    }

    #[test]
    fn neutral_balance_stretches_each_channel() {
        let mut im = solid(100, 10, [230, 225, 200]); // yellowish paper
        for y in 0..10u32 {
            for x in 0..50u32 {
                let i = (y as usize * 100 + x as usize) * 3;
                im.data[i..i + 3].copy_from_slice(&[60, 50, 40]);
            }
        }
        let out = apply(
            &im,
            &Adjustments {
                balance: ColorBalance::Neutral,
                ..Adjustments::default()
            },
        );
        let at = |x: u32, y: u32| {
            let i = (y as usize * 100 + x as usize) * 3;
            &out.data[i..i + 3]
        };
        assert_eq!(at(90, 5), [255, 255, 255]);
        assert_eq!(at(10, 5), [0, 0, 0]);
    }

    #[test]
    fn sharpen_and_descreen_keep_size() {
        let im = solid(30, 30, [128, 64, 32]);
        for adj in [
            Adjustments {
                sharpen: Sharpen::Strong,
                ..Adjustments::default()
            },
            Adjustments {
                descreen: true,
                ..Adjustments::default()
            },
        ] {
            assert_eq!((apply(&im, &adj).width, apply(&im, &adj).height), (30, 30));
        }
    }
}
