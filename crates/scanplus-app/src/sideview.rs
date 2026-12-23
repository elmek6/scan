//! The settings column at the left, with the Prescan bar under it.

use iced::Element;
use iced::widget::Space;

use crate::window::{MainWindow, Message};

/// Draws it.
pub fn view(_window: &MainWindow) -> Element<'_, Message> {
    Space::new().into()
}
