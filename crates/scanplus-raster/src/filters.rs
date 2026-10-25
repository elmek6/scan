//! Blur and sharpen filters (`descreen`, `sharpen`). Implemented as a true separable Gaussian
//! convolution with edge-clamped borders, rather than Pillow's three-pass box-blur
//! approximation of the same filter; the pixels are close but not bit-identical to Pillow's
//! (see `ASAMALAR.md` > Bilinen sapmalar).

use crate::image::Picture;

fn gaussian_kernel(sigma: f64) -> Vec<f64> {
    let radius = (sigma * 3.0).ceil().max(1.0) as i64;
    let mut kernel: Vec<f64> = (-radius..=radius)
        .map(|i| (-(i as f64 * i as f64) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f64 = kernel.iter().sum();
    for k in &mut kernel {
        *k /= sum;
    }
    kernel
}

fn blur_axis_horizontal(image: &Picture, kernel: &[f64]) -> Vec<f64> {
    let (w, h, channels) = (image.width as i64, image.height as i64, image.channels());
    let radius = (kernel.len() / 2) as i64;
    let mut out = vec![0.0; (w * h) as usize * channels];
    for y in 0..h {
        for x in 0..w {
            for c in 0..channels {
                let mut acc = 0.0;
                for (k, &weight) in kernel.iter().enumerate() {
                    let sx = (x + k as i64 - radius).clamp(0, w - 1);
                    let idx = (y as usize * w as usize + sx as usize) * channels + c;
                    acc += f64::from(image.data[idx]) * weight;
                }
                out[(y as usize * w as usize + x as usize) * channels + c] = acc;
            }
        }
    }
    out
}

fn blur_axis_vertical(
    buf: &[f64],
    width: u32,
    height: u32,
    channels: usize,
    kernel: &[f64],
) -> Vec<f64> {
    let (w, h) = (width as i64, height as i64);
    let radius = (kernel.len() / 2) as i64;
    let mut out = vec![0.0; buf.len()];
    for y in 0..h {
        for x in 0..w {
            for c in 0..channels {
                let mut acc = 0.0;
                for (k, &weight) in kernel.iter().enumerate() {
                    let sy = (y + k as i64 - radius).clamp(0, h - 1);
                    acc += buf[(sy as usize * w as usize + x as usize) * channels + c] * weight;
                }
                out[(y as usize * w as usize + x as usize) * channels + c] = acc;
            }
        }
    }
    out
}

/// The picture softened with a Gaussian blur of the given radius (standard deviation).
#[must_use]
pub fn gaussian_blur(image: &Picture, radius: f64) -> Picture {
    if radius <= 0.0 {
        return image.clone();
    }
    let kernel = gaussian_kernel(radius);
    let h_pass = blur_axis_horizontal(image, &kernel);
    let v_pass = blur_axis_vertical(
        &h_pass,
        image.width,
        image.height,
        image.channels(),
        &kernel,
    );
    Picture {
        width: image.width,
        height: image.height,
        space: image.space,
        data: v_pass
            .into_iter()
            .map(|v| v.round().clamp(0.0, 255.0) as u8)
            .collect(),
    }
}

/// The picture sharpened: pixels where the original differs from a blurred copy by at least
/// `threshold` are pushed `percent` % further away from the blur.
#[must_use]
pub fn unsharp_mask(image: &Picture, radius: f64, percent: i32, threshold: u8) -> Picture {
    let blurred = gaussian_blur(image, radius);
    let mut data = Vec::with_capacity(image.data.len());
    for (&orig, &blur) in image.data.iter().zip(blurred.data.iter()) {
        let diff = i32::from(orig) - i32::from(blur);
        if diff.unsigned_abs() < u32::from(threshold) {
            data.push(orig);
        } else {
            let sharpened = i32::from(orig) + diff * percent / 100;
            data.push(sharpened.clamp(0, 255) as u8);
        }
    }
    Picture {
        width: image.width,
        height: image.height,
        space: image.space,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::ColorSpace;

    #[test]
    fn blur_and_sharpen_keep_size() {
        let im = Picture::filled(10, 8, ColorSpace::Rgb, &[10, 120, 230]);
        assert_eq!(
            (
                gaussian_blur(&im, 1.2).width,
                gaussian_blur(&im, 1.2).height
            ),
            (10, 8)
        );
        assert_eq!(
            (
                unsharp_mask(&im, 2.0, 150, 2).width,
                unsharp_mask(&im, 2.0, 150, 2).height
            ),
            (10, 8)
        );
    }

    #[test]
    fn blur_of_flat_color_is_unchanged() {
        let im = Picture::filled(6, 6, ColorSpace::Gray, &[200]);
        assert!(gaussian_blur(&im, 1.5).data.iter().all(|&v| v == 200));
    }
}
