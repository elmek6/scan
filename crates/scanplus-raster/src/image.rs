//! A picture (grey, colour or one-bit) held as a flat byte buffer, and the operations on it that
//! need no geometry: colour conversion, lookup tables, histograms, whole-turn rotation and
//! thresholding. Mirrors Pillow's `L`, `RGB` and `1` modes.

/// How a picture's pixels are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorSpace {
    /// One byte per pixel, 0 (black) to 255 (white).
    Gray,
    /// Three bytes per pixel, red, green, blue.
    Rgb,
    /// One byte per pixel, 0 or 255 only (Pillow's packed `1` mode, unpacked for simplicity).
    Bilevel,
}

impl ColorSpace {
    /// Bytes per pixel in [`Picture::data`].
    #[must_use]
    pub fn channels(self) -> usize {
        match self {
            Self::Gray | Self::Bilevel => 1,
            Self::Rgb => 3,
        }
    }
}

/// A decoded picture: width, height and one byte (or three, for colour) per pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Pixel storage.
    pub space: ColorSpace,
    /// Row-major pixel bytes, `space.channels()` per pixel.
    pub data: Vec<u8>,
}

impl Picture {
    /// A new picture of the given size, filled with `fill` (one byte per channel, repeated).
    #[must_use]
    pub fn filled(width: u32, height: u32, space: ColorSpace, fill: &[u8]) -> Self {
        let channels = space.channels();
        let mut data = Vec::with_capacity(width as usize * height as usize * channels);
        for _ in 0..(width as usize * height as usize) {
            data.extend_from_slice(fill);
        }
        Self {
            width,
            height,
            space,
            data,
        }
    }

    /// A picture built from already-interleaved pixel bytes.
    #[must_use]
    pub fn from_bytes(width: u32, height: u32, space: ColorSpace, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            space,
            data,
        }
    }

    /// Bytes per pixel.
    #[must_use]
    pub fn channels(&self) -> usize {
        self.space.channels()
    }

    /// The picture converted to `L` (one byte per pixel), using Pillow's integer luma weights
    /// for colour (`(r*19595 + g*38470 + b*7471 + 0x8000) >> 16`), or a straight copy otherwise.
    #[must_use]
    pub fn to_gray(&self) -> Self {
        match self.space {
            ColorSpace::Gray | ColorSpace::Bilevel => Self {
                width: self.width,
                height: self.height,
                space: ColorSpace::Gray,
                data: self.data.clone(),
            },
            ColorSpace::Rgb => {
                let (chunks, _) = self.data.as_chunks::<3>();
                let mut data = Vec::with_capacity(chunks.len());
                for px in chunks {
                    let (r, g, b) = (u32::from(px[0]), u32::from(px[1]), u32::from(px[2]));
                    let l = (r * 19595 + g * 38470 + b * 7471 + 0x8000) >> 16;
                    data.push(l as u8);
                }
                Self {
                    width: self.width,
                    height: self.height,
                    space: ColorSpace::Gray,
                    data,
                }
            }
        }
    }

    /// The picture converted to `RGB`, replicating a grey value across channels.
    #[must_use]
    pub fn to_rgb(&self) -> Self {
        match self.space {
            ColorSpace::Rgb => self.clone(),
            ColorSpace::Gray | ColorSpace::Bilevel => {
                let mut data = Vec::with_capacity(self.data.len() * 3);
                for &v in &self.data {
                    data.extend_from_slice(&[v, v, v]);
                }
                Self {
                    width: self.width,
                    height: self.height,
                    space: ColorSpace::Rgb,
                    data,
                }
            }
        }
    }

    /// `255 - v` on every byte (Pillow's `ImageOps.invert`, for `L`/`RGB` pictures).
    #[must_use]
    pub fn inverted(&self) -> Self {
        Self {
            data: self.data.iter().map(|v| 255 - v).collect(),
            ..self.clone()
        }
    }

    /// Per-channel brightness histograms (one for `L`/`Bilevel`, three for `RGB`).
    #[must_use]
    pub fn histograms(&self) -> Vec<[u64; 256]> {
        let channels = self.channels();
        let mut hists = vec![[0u64; 256]; channels];
        for px in self.data.chunks_exact(channels) {
            for (c, &v) in px.iter().enumerate() {
                hists[c][v as usize] += 1;
            }
        }
        hists
    }

    /// The same lookup table applied to every channel of every pixel (Pillow's
    /// `image.point(lut)` on `L`, or `image.point(lut * 3)` on `RGB`).
    #[must_use]
    pub fn with_lut(&self, lut: &[u8; 256]) -> Self {
        Self {
            data: self.data.iter().map(|&v| lut[v as usize]).collect(),
            ..self.clone()
        }
    }

    /// A different lookup table per channel (`RGB` only); `luts.len()` must equal
    /// `self.channels()`.
    #[must_use]
    pub fn with_channel_luts(&self, luts: &[[u8; 256]]) -> Self {
        let channels = self.channels();
        let mut data = Vec::with_capacity(self.data.len());
        for px in self.data.chunks_exact(channels) {
            for (c, &v) in px.iter().enumerate() {
                data.push(luts[c][v as usize]);
            }
        }
        Self {
            data,
            ..self.clone()
        }
    }

    /// Black and white: a `Bilevel` picture, white where the (gray) value is at least
    /// `threshold`. Matches Pillow's `image.point(...).convert('1', dither=Dither.NONE)`.
    #[must_use]
    pub fn to_bilevel(&self, threshold: u8) -> Self {
        let gray = self.to_gray();
        Self {
            width: gray.width,
            height: gray.height,
            space: ColorSpace::Bilevel,
            data: gray
                .data
                .iter()
                .map(|&v| if v >= threshold { 255 } else { 0 })
                .collect(),
        }
    }

    fn pixel_at(&self, x: u32, y: u32) -> &[u8] {
        let channels = self.channels();
        let i = (y as usize * self.width as usize + x as usize) * channels;
        &self.data[i..i + channels]
    }

    /// Built from a function giving each output pixel's source coordinate in `self`.
    fn remapped(
        &self,
        new_width: u32,
        new_height: u32,
        src: impl Fn(u32, u32) -> (u32, u32),
    ) -> Self {
        let channels = self.channels();
        let mut data = vec![0u8; new_width as usize * new_height as usize * channels];
        for y in 0..new_height {
            for x in 0..new_width {
                let (sx, sy) = src(x, y);
                let out = (y as usize * new_width as usize + x as usize) * channels;
                data[out..out + channels].copy_from_slice(self.pixel_at(sx, sy));
            }
        }
        Self {
            width: new_width,
            height: new_height,
            space: self.space,
            data,
        }
    }

    /// The picture turned 90° clockwise (Pillow's `Transpose.ROTATE_270`).
    #[must_use]
    pub fn rotated_cw(&self) -> Self {
        let (w, h) = (self.width, self.height);
        self.remapped(h, w, move |x, y| (y, h - 1 - x))
    }

    /// The picture turned 90° counter-clockwise (Pillow's `Transpose.ROTATE_90`).
    #[must_use]
    pub fn rotated_ccw(&self) -> Self {
        let (w, h) = (self.width, self.height);
        self.remapped(h, w, move |x, y| (w - 1 - y, x))
    }

    /// The picture turned 180° (Pillow's `Transpose.ROTATE_180`).
    #[must_use]
    pub fn rotated_half(&self) -> Self {
        let (w, h) = (self.width, self.height);
        self.remapped(w, h, move |x, y| (w - 1 - x, h - 1 - y))
    }

    /// The picture mirrored left to right (Pillow's `Transpose.FLIP_LEFT_RIGHT`).
    #[must_use]
    pub fn flipped_horizontal(&self) -> Self {
        let w = self.width;
        self.remapped(w, self.height, move |x, y| (w - 1 - x, y))
    }

    /// The picture with blank (white) paper under it up to `height` lines: what a scan that was
    /// stopped halfway looks like.
    #[must_use]
    pub fn padded_to_height(&self, height: u32) -> Self {
        if height <= self.height {
            return self.clone();
        }
        let channels = self.channels();
        let white = vec![255u8; channels];
        let mut whole = Self::filled(self.width, height, self.space, &white);
        for y in 0..self.height {
            let src = y as usize * self.width as usize * channels;
            let dst = y as usize * self.width as usize * channels;
            whole.data[dst..dst + self.width as usize * channels]
                .copy_from_slice(&self.data[src..src + self.width as usize * channels]);
        }
        whole
    }

    /// The part of this picture inside `(left, top, width, height)`, in pixels.
    #[must_use]
    pub fn cropped(&self, left: i64, top: i64, width: i64, height: i64) -> Self {
        let channels = self.channels();
        let mut data = vec![0u8; width as usize * height as usize * channels];
        for y in 0..height {
            let sy = (top + y).clamp(0, i64::from(self.height) - 1) as u32;
            for x in 0..width {
                let sx = (left + x).clamp(0, i64::from(self.width) - 1) as u32;
                let within = top + y >= 0
                    && top + y < i64::from(self.height)
                    && left + x >= 0
                    && left + x < i64::from(self.width);
                let out = (y as usize * width as usize + x as usize) * channels;
                if within {
                    data[out..out + channels].copy_from_slice(self.pixel_at(sx, sy));
                }
            }
        }
        Self {
            width: width as u32,
            height: height as u32,
            space: self.space,
            data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gray_conversion_matches_pillow_luma() {
        let rgb = Picture::from_bytes(1, 1, ColorSpace::Rgb, vec![200, 100, 50]);
        assert_eq!(rgb.to_gray().data, vec![124]);
    }

    #[test]
    fn invert_flips_every_byte() {
        let rgb = Picture::from_bytes(1, 1, ColorSpace::Rgb, vec![200, 100, 50]);
        assert_eq!(rgb.inverted().data, vec![55, 155, 205]);
    }

    #[test]
    fn rotate_cw_moves_bottom_left_to_top_left() {
        // 2x2: TL, TR / BL, BR.
        let im = Picture::from_bytes(2, 2, ColorSpace::Gray, vec![1, 2, 3, 4]);
        let turned = im.rotated_cw();
        assert_eq!((turned.width, turned.height), (2, 2));
        assert_eq!(turned.data, vec![3, 1, 4, 2]);
    }

    #[test]
    fn rotate_ccw_moves_top_right_to_top_left() {
        let im = Picture::from_bytes(2, 2, ColorSpace::Gray, vec![1, 2, 3, 4]);
        let turned = im.rotated_ccw();
        assert_eq!(turned.data, vec![2, 4, 1, 3]);
    }

    #[test]
    fn rotate_half_reverses_everything() {
        let im = Picture::from_bytes(2, 2, ColorSpace::Gray, vec![1, 2, 3, 4]);
        assert_eq!(im.rotated_half().data, vec![4, 3, 2, 1]);
    }

    #[test]
    fn threshold_matches_python_example() {
        let im = Picture::from_bytes(1, 1, ColorSpace::Rgb, vec![200, 100, 50]);
        let bw = im.to_bilevel(100);
        assert_eq!(bw.space, ColorSpace::Bilevel);
        assert_eq!(bw.data, vec![255]); // gray 123 >= 100
    }

    #[test]
    fn pad_to_height_keeps_top_and_fills_white() {
        let im = Picture::from_bytes(1, 2, ColorSpace::Gray, vec![10, 20]);
        let padded = im.padded_to_height(4);
        assert_eq!(padded.data, vec![10, 20, 255, 255]);
        assert_eq!(im.padded_to_height(1).data, vec![10, 20]); // no shrinking
    }
}
