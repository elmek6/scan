//! The keyboard shortcuts, as data (ScanIt's own `_build_menus` and toolbar `setShortcut`s):
//! which key with which modifiers carries out which [`Action`]. No Slint here: the window hands
//! over the key's text and the modifiers, so the table is tested without a window.

use crate::action::Action;

/// A key the shortcuts use besides letters and figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    /// F5.
    F5,
    /// F6.
    F6,
    /// Escape.
    Escape,
}

/// A key as the window reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A character key (a letter in either case, a figure, a comma).
    Char(char),
    /// A key with a name.
    Named(Named),
}

/// Which modifiers are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    /// Ctrl.
    pub ctrl: bool,
    /// Shift.
    pub shift: bool,
    /// Alt.
    pub alt: bool,
}

const fn ctrl() -> Mods {
    Mods {
        ctrl: true,
        shift: false,
        alt: false,
    }
}

const fn ctrl_shift() -> Mods {
    Mods {
        ctrl: true,
        shift: true,
        alt: false,
    }
}

const NONE: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};

/// Every shortcut: key, modifiers, command.
pub const SHORTCUTS: &[(Key, Mods, Action)] = &[
    (Key::Char('s'), ctrl(), Action::Save),
    (Key::Char('p'), ctrl(), Action::Print),
    (Key::Char('o'), ctrl(), Action::AddPictures),
    (Key::Char('w'), ctrl(), Action::Close),
    (Key::Char(','), ctrl(), Action::Settings),
    (Key::Char('z'), ctrl(), Action::Undo),
    (Key::Char('y'), ctrl(), Action::Redo),
    (Key::Char('c'), ctrl(), Action::CopyScan),
    (Key::Named(Named::F5), NONE, Action::Prescan),
    (Key::Named(Named::F6), NONE, Action::ScanCropBox),
    (Key::Named(Named::Escape), NONE, Action::Abort),
    (Key::Char('f'), ctrl(), Action::FindOriginals),
    (Key::Char('a'), ctrl(), Action::WholeBed),
    (Key::Char('0'), ctrl(), Action::FitToWindow),
    (
        Key::Char('0'),
        Mods {
            ctrl: true,
            shift: false,
            alt: true,
        },
        Action::ActualSize,
    ),
    (Key::Char('1'), ctrl(), Action::ShowPreview),
    (Key::Char('u'), ctrl(), Action::ShowCoordinateRulers),
    (Key::Char('r'), ctrl(), Action::RotateRight),
    (Key::Char('r'), ctrl_shift(), Action::RotateLeft),
    (Key::Char('l'), ctrl(), Action::FlipHorizontal),
    (Key::Char('l'), ctrl_shift(), Action::FlipVertical),
];

/// The command a key with these modifiers carries out, if any. Letters match in either case
/// (Shift makes them capitals).
#[must_use]
pub fn action_for(key: Key, mods: Mods) -> Option<Action> {
    let key = match key {
        Key::Char(c) => Key::Char(c.to_ascii_lowercase()),
        named @ Key::Named(_) => named,
    };
    SHORTCUTS
        .iter()
        .find(|(k, m, _)| *k == key && *m == mods)
        .map(|(_, _, action)| *action)
}

/// The shortcut shown after a command's name, e.g. `Ctrl+Shift+R`.
#[must_use]
pub fn shortcut_text(action: Action) -> Option<String> {
    let (key, mods, _) = SHORTCUTS.iter().find(|(_, _, a)| *a == action)?;
    let mut text = String::new();
    if mods.ctrl {
        text.push_str("Ctrl+");
    }
    if mods.alt {
        text.push_str("Alt+");
    }
    if mods.shift {
        text.push_str("Shift+");
    }
    match key {
        Key::Char(c) => text.push(c.to_ascii_uppercase()),
        Key::Named(Named::F5) => text.push_str("F5"),
        Key::Named(Named::F6) => text.push_str("F6"),
        Key::Named(Named::Escape) => text.push_str("Esc"),
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scanit_shortcuts_find_their_commands() {
        assert_eq!(action_for(Key::Char('z'), ctrl()), Some(Action::Undo));
        assert_eq!(
            action_for(Key::Char('R'), ctrl_shift()),
            Some(Action::RotateLeft)
        );
        assert_eq!(
            action_for(Key::Char('r'), ctrl()),
            Some(Action::RotateRight)
        );
        assert_eq!(
            action_for(Key::Named(Named::F5), NONE),
            Some(Action::Prescan)
        );
        assert_eq!(
            action_for(Key::Char('z'), NONE),
            None,
            "a plain letter is typing"
        );
        assert_eq!(
            shortcut_text(Action::FlipVertical).as_deref(),
            Some("Ctrl+Shift+L")
        );
        assert_eq!(
            shortcut_text(Action::ActualSize).as_deref(),
            Some("Ctrl+Alt+0")
        );
    }

    #[test]
    fn no_key_is_taken_twice() {
        for (i, (k, m, _)) in SHORTCUTS.iter().enumerate() {
            for (k2, m2, _) in SHORTCUTS.iter().skip(i + 1) {
                assert!(!(k == k2 && m == m2), "{k:?} {m:?} twice");
            }
        }
    }
}
