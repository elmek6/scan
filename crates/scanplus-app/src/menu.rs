//! Which [`Action`]s sit in each menu, and in which group (a separator falls between groups a
//! and b). The grouping follows ScanIt's own `main_window.py::_build_menus`; two adjacent
//! Python groups are merged into one Rust group here and there to keep the Slint side to two
//! groups per menu, which loses a cosmetic separator but no command.

use crate::action::{Action, Availability};

/// File menu, first group: the everyday commands.
pub const FILE_A: &[Action] = &[
    Action::Save,
    Action::Print,
    Action::AddPictures,
    Action::OpenOutputFolder,
    Action::Close,
];
/// File menu, second group: settings and leaving.
pub const FILE_B: &[Action] = &[Action::Settings, Action::Exit];

/// Edit menu, first group: undo/redo.
pub const EDIT_A: &[Action] = &[Action::Undo, Action::Redo];
/// Edit menu, second group: acting on the selected scans.
pub const EDIT_B: &[Action] = &[Action::CopyScan, Action::DeleteSelected];

/// Scan menu, first group: scanning and the crop box.
pub const SCAN_A: &[Action] = &[
    Action::Prescan,
    Action::ScanCropBox,
    Action::Abort,
    Action::FindOriginals,
    Action::WholeBed,
];
/// Scan menu, second group: finding scanners.
pub const SCAN_B: &[Action] = &[Action::FindScanners];

/// View menu: one group, as in ScanIt (no separators there).
pub const VIEW_A: &[Action] = &[
    Action::FitToWindow,
    Action::ActualSize,
    Action::ShowPreview,
    Action::ShowCoordinateRulers,
];

/// Help menu: one group.
pub const HELP_A: &[Action] = &[Action::About];

/// Every action placed in some menu, each one once; used to check the table stays complete.
#[must_use]
pub fn all_menu_actions() -> Vec<Action> {
    [
        FILE_A, FILE_B, EDIT_A, EDIT_B, SCAN_A, SCAN_B, VIEW_A, HELP_A,
    ]
    .into_iter()
    .flatten()
    .copied()
    .collect()
}

/// A line of a card's menu button (ScanIt's own `card_menu`): that card alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardCommand {
    /// Copy the card's picture, finished as it is saved.
    Copy,
    /// Save the card alone.
    Save,
    /// Print the card alone.
    Print,
    /// Hand the card's picture to Paint, as a file of its own.
    Paint,
    /// A mother only: add picture files to its group.
    Open,
}

impl CardCommand {
    /// The menu line's text.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Copy => "Copy",
            Self::Save => "Save...",
            Self::Print => "Print...",
            Self::Paint => "Open with Paint",
            Self::Open => "Open...",
        }
    }

    /// The menu line's icon.
    #[must_use]
    pub fn icon(self) -> &'static str {
        match self {
            Self::Copy => "page_copy",
            Self::Save => "diskette",
            Self::Print => "printer",
            Self::Paint => "paintbrush",
            Self::Open => "folder",
        }
    }

    /// Whether it works now, or which stage brings it (the same as the window's own command).
    #[must_use]
    pub fn availability(self) -> Availability {
        match self {
            Self::Save => Action::Save.availability(),
            Self::Print => Action::Print.availability(),
            Self::Copy | Self::Paint | Self::Open => Availability::Ready,
        }
    }
}

/// A scan card's menu.
pub const SCAN_CARD_MENU: &[CardCommand] = &[
    CardCommand::Copy,
    CardCommand::Save,
    CardCommand::Print,
    CardCommand::Paint,
];

/// A mother card's menu: also Open... (add picture files to its group).
pub const MOTHER_CARD_MENU: &[CardCommand] = &[
    CardCommand::Copy,
    CardCommand::Save,
    CardCommand::Print,
    CardCommand::Paint,
    CardCommand::Open,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_menu_action_appears_once() {
        let all = all_menu_actions();
        let mut sorted = all.clone();
        sorted.sort_by_key(|a| format!("{a:?}"));
        sorted.dedup();
        assert_eq!(all.len(), sorted.len(), "a menu action is listed twice");
    }
}
