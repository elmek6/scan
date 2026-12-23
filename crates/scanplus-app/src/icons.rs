//! The FatCow icons ScanIt ships (`assets/icons`), compiled in at their toolbar size (24 px)
//! and made into pictures once. No icon is redrawn: these are ScanIt's own files.

use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::image::Handle;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        /// The PNG file of the icon called `name`.
        fn file(name: &str) -> Option<&'static [u8]> {
            Some(match name {
                $($name => include_bytes!(concat!("../../../assets/icons/", $name, "-24.png")),)*
                _ => return None,
            })
        }
        #[cfg(test)]
        const NAMES: &[&str] = &[$($name),*];
    };
}

icons!(
    "add",
    "arrow_refresh",
    "arrow_rotate_clockwise",
    "arrow_rotate_anticlockwise",
    "arrow_undo",
    "arrow_redo",
    "bin",
    "cancel",
    "check_box_uncheck",
    "check_boxes",
    "cog",
    "cross",
    "cursor",
    "diskette",
    "folder",
    "folder_explorer",
    "hand",
    "image_add",
    "information",
    "menu",
    "page_copy",
    "paintbrush",
    "resultset_first",
    "resultset_previous",
    "resultset_next",
    "resultset_last",
    "printer",
    "ruler",
    "scanner",
    "setting_tools",
    "shape_flip_horizontal",
    "shape_flip_vertical",
    "transform_crop",
    "transform_rotate",
    "zoom_fit",
);

/// A PNG file as straight RGBA: width, height, pixels.
pub fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    let used = data.get(..info.buffer_size())?;
    let rgba = match info.color_type {
        png::ColorType::Rgba => used.to_vec(),
        png::ColorType::GrayscaleAlpha => used
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

thread_local! {
    static MADE: RefCell<HashMap<String, Option<Handle>>> = RefCell::new(HashMap::new());
}

/// The icon called `name` ([`crate::action::Action::icon`]), if there is one.
pub fn icon(name: &str) -> Option<Handle> {
    MADE.with(|made| {
        made.borrow_mut()
            .entry(name.to_owned())
            .or_insert_with(|| {
                let (w, h, rgba) = decode(file(name)?)?;
                Some(Handle::from_rgba(w, h, rgba))
            })
            .clone()
    })
}

/// The program's icon for the title bar and the task bar.
pub fn program() -> Option<iced::window::Icon> {
    let (w, h, rgba) = decode(include_bytes!("../../../assets/app/scanplus.png"))?;
    iced::window::icon::from_rgba(rgba, w, h).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_can_be_drawn() {
        for name in NAMES {
            assert!(icon(name).is_some(), "{name}");
        }
        assert!(icon("no such icon").is_none());
        assert!(program().is_some());
    }

    #[test]
    fn every_command_with_an_icon_finds_it() {
        for action in crate::menu::all_menu_actions() {
            if let Some(name) = action.icon() {
                assert!(icon(name).is_some(), "{name}");
            }
        }
    }
}
