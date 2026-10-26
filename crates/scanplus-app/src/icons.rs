//! Looks up a FatCow icon, compiled into `ui/main.slint`'s `Icons` global, by the name
//! [`crate::action::Action::icon`] gives. The icons themselves are not redrawn or
//! re-decoded here: Slint embeds the PNG files ScanIt ships (`assets/icons`) at build time.

use crate::ui::Icons;

/// The icon called `name`, or an empty image when there is no such name.
pub fn icon_image(icons: &Icons, name: &str) -> slint::Image {
    match name {
        "add" => icons.get_add(),
        "arrow_refresh" => icons.get_arrow_refresh(),
        "arrow_rotate_clockwise" => icons.get_arrow_rotate_clockwise(),
        "arrow_rotate_anticlockwise" => icons.get_arrow_rotate_anticlockwise(),
        "arrow_undo" => icons.get_arrow_undo(),
        "arrow_redo" => icons.get_arrow_redo(),
        "bin" => icons.get_bin(),
        "cancel" => icons.get_cancel(),
        "check_box_uncheck" => icons.get_check_box_uncheck(),
        "check_boxes" => icons.get_check_boxes(),
        "cog" => icons.get_cog(),
        "cross" => icons.get_cross(),
        "cursor" => icons.get_cursor(),
        "diskette" => icons.get_diskette(),
        "folder" => icons.get_folder(),
        "folder_explorer" => icons.get_folder_explorer(),
        "hand" => icons.get_hand(),
        "image_add" => icons.get_image_add(),
        "information" => icons.get_information(),
        "menu" => icons.get_menu(),
        "page_copy" => icons.get_page_copy(),
        "paintbrush" => icons.get_paintbrush(),
        "printer" => icons.get_printer(),
        "ruler" => icons.get_ruler(),
        "scanner" => icons.get_scanner(),
        "setting_tools" => icons.get_setting_tools(),
        "shape_flip_horizontal" => icons.get_shape_flip_horizontal(),
        "shape_flip_vertical" => icons.get_shape_flip_vertical(),
        "transform_crop" => icons.get_transform_crop(),
        "transform_rotate" => icons.get_transform_rotate(),
        "zoom_fit" => icons.get_zoom_fit(),
        _ => icons.get_none(),
    }
}
