//! The menu bar, the pop-up menus and the status bar.

use iced::Element;
use iced::widget::Space;

use crate::window::{MainWindow, Message};

/// Draws it.
pub fn bar(_window: &MainWindow) -> Element<'_, Message> {
    Space::new().into()
}

/// Draws it.
pub fn status(_window: &MainWindow) -> Element<'_, Message> {
    Space::new().into()
}

/// The open pop-up menu, over everything.
pub fn layer(_window: &MainWindow) -> Option<Element<'_, Message>> {
    None
}
