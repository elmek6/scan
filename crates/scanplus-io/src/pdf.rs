//! PDF encoding, one page per picture. Pixels are Flate-compressed (not JPEG/DCT, even for
//! colour): simpler to write correctly, and `AGENTS.md` already accepts that saved bytes need
//! not match Pillow's, only the decoded picture.

use std::io;

use miniz_oxide::deflate::{CompressionLevel, compress_to_vec_zlib};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};
use scanplus_raster::{ColorSpace, Picture};

use crate::pack_bilevel_rows;

const POINTS_PER_INCH: f64 = 72.0;

/// `pictures` (one per page) and their scan dpi, written as a single PDF file.
///
/// # Errors
/// Never fails today (`compress_to_vec_zlib` cannot), but returns `io::Result` so callers can
/// treat every format the same way.
pub fn encode(pictures: &[Picture], dpis: &[f64]) -> io::Result<Vec<u8>> {
    let mut pdf = Pdf::new();
    let mut next_id = 1;
    let mut alloc = || {
        let id = Ref::new(next_id);
        next_id += 1;
        id
    };

    let catalog_id = alloc();
    let page_tree_id = alloc();
    let page_ids: Vec<Ref> = pictures.iter().map(|_| alloc()).collect();

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id)
        .kids(page_ids.iter().copied())
        .count(page_ids.len() as i32);

    for ((picture, &dpi), &page_id) in pictures.iter().zip(dpis.iter()).zip(page_ids.iter()) {
        let image_id = alloc();
        let content_id = alloc();
        let image_name = Name(b"Im1");

        let w_pt = (f64::from(picture.width) / dpi * POINTS_PER_INCH) as f32;
        let h_pt = (f64::from(picture.height) / dpi * POINTS_PER_INCH) as f32;

        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, w_pt, h_pt));
        page.parent(page_tree_id);
        page.contents(content_id);
        page.resources().x_objects().pair(image_name, image_id);
        page.finish();

        let level = CompressionLevel::DefaultLevel as u8;
        let (bytes, bits_per_component, is_rgb) = match picture.space {
            ColorSpace::Rgb => (compress_to_vec_zlib(&picture.data, level), 8, true),
            ColorSpace::Gray => (compress_to_vec_zlib(&picture.data, level), 8, false),
            ColorSpace::Bilevel => (
                compress_to_vec_zlib(&pack_bilevel_rows(picture), level),
                1,
                false,
            ),
        };

        let mut image = pdf.image_xobject(image_id, &bytes);
        image.filter(Filter::FlateDecode);
        image.width(picture.width as i32);
        image.height(picture.height as i32);
        if is_rgb {
            image.color_space().device_rgb();
        } else {
            image.color_space().device_gray();
        }
        image.bits_per_component(bits_per_component);
        image.finish();

        let mut content = Content::new();
        content.save_state();
        content.transform([w_pt, 0.0, 0.0, h_pt, 0.0, 0.0]);
        content.x_object(image_name);
        content.restore_state();
        pdf.stream(content_id, &content.finish());
    }

    Ok(pdf.finish())
}
