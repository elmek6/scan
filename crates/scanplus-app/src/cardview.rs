//! The session panel at the right: the group list, the cards and the Save / Print row.

use iced::Element;
use iced::widget::Space;

use crate::window::{MainWindow, Message};

/// Draws it.
pub fn view(_window: &MainWindow) -> Element<'_, Message> {
    Space::new().into()
}
