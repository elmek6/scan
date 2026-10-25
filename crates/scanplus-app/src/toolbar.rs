//! The buttons of the main toolbar and the session panel, as plain [`Action`] lists (`None`
//! stands for a separator). Taken from ScanIt's own `main_window.py::_build_ui`.

use crate::action::Action;

/// The main toolbar, left to right.
pub const MAIN_TOOLBAR: &[Option<Action>] = &[
    Some(Action::Undo),
    Some(Action::Redo),
    None,
    Some(Action::SelectTool),
    Some(Action::HoldTool),
    Some(Action::MeasureTool),
    Some(Action::StraightenTool),
    Some(Action::FitToWindow),
    None,
    Some(Action::RotateRight),
    Some(Action::RotateLeft),
    Some(Action::FlipHorizontal),
    Some(Action::FlipVertical),
];

/// The session panel's top row (beside the group drop-down).
pub const PANEL_TOP: &[Option<Action>] =
    &[Some(Action::SelectAllCards), Some(Action::SelectNoneCards)];

/// The session panel's bottom row.
pub const PANEL_BOTTOM: &[Option<Action>] = &[Some(Action::Save), Some(Action::Print)];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toolbars_hold_no_duplicate_action() {
        for toolbar in [MAIN_TOOLBAR, PANEL_TOP, PANEL_BOTTOM] {
            let mut actions: Vec<Action> = toolbar.iter().filter_map(|t| *t).collect();
            let before = actions.len();
            actions.sort_by_key(|a| format!("{a:?}"));
            actions.dedup();
            assert_eq!(actions.len(), before);
        }
    }
}
