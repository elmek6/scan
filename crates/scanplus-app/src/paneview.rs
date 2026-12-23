//! The middle view: the picture, the crop box, the coordinate rulers.

use iced::Element;
use iced::widget::Space;

use crate::window::{MainWindow, Message};

/// Draws it.
pub fn view(_window: &MainWindow) -> Element<'_, Message> {
    Space::new().into()
}
