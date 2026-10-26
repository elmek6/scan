//! Every command the menus and toolbar carry out, as data (AGENTS.md: "her şey bir komut").
//! Menu lines, toolbar buttons and their icons are all read off this list, so they cannot
//! drift apart. The labels and groupings are ScanIt's own (`main_window.py::_build_menus`
//! and `_build_ui`).

/// A command of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    // ---- File
    /// Write the ticked (or shown) scans to disk.
    Save,
    /// Print the ticked (or shown) scans.
    Print,
    /// Add pictures from files to the session.
    AddPictures,
    /// Open the folder scans are saved into.
    OpenOutputFolder,
    /// Close the session, discarding its scans.
    Close,
    /// The program's settings window.
    Settings,
    /// Leave the program.
    Exit,
    // ---- Edit
    /// Take back the last change.
    Undo,
    /// Do the change that was taken back again.
    Redo,
    /// Copy the shown scan to the clipboard.
    CopyScan,
    /// Delete the ticked (or shown) scans.
    DeleteSelected,
    // ---- Scan
    /// Scan the whole bed at a low resolution, to draw the crop box on.
    Prescan,
    /// Scan the crop box again, at the chosen resolution.
    ScanCropBox,
    /// Stop a running prescan or scan.
    Abort,
    /// Guess the crop box from where the originals lie on the bed.
    FindOriginals,
    /// Set the crop box to the whole bed.
    WholeBed,
    /// Look for scanners again.
    FindScanners,
    // ---- View
    /// Scale the view so the whole picture fits in the window.
    FitToWindow,
    /// Show the picture at its own resolution (1:1).
    ActualSize,
    /// Show the preview in the middle, instead of a scan.
    ShowPreview,
    /// Show or hide the mm rulers along the view's edges.
    ShowCoordinateRulers,
    // ---- Help
    /// What this program is, and whose icons it uses.
    About,
    // ---- toolbar only (no menu line; the Python buttons carry their own shortcut)
    /// Dragging on the view draws the crop box.
    SelectTool,
    /// Dragging on the view moves the picture.
    HoldTool,
    /// Dragging on a scan lays a ruler on it.
    MeasureTool,
    /// Dragging along a line of a scan turns it level.
    StraightenTool,
    /// Turn the selected scans 90° clockwise.
    RotateRight,
    /// Turn the selected scans 90° counter-clockwise.
    RotateLeft,
    /// Mirror the selected scans left to right.
    FlipHorizontal,
    /// Mirror the selected scans top to bottom.
    FlipVertical,
    // ---- session panel only
    /// Tick every listed card, mothers too.
    SelectAllCards,
    /// Untick every listed card.
    SelectNoneCards,
}

/// Which stage of `ASAMALAR.md` brings a command's behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    /// B2 — preview and scanning.
    Preview,
    /// B3 — groups and cards.
    Groups,
    /// B4 — rulers and fine rotation.
    Rulers,
    /// B5 — the Save page and Settings window.
    Save,
    /// B6 — printing.
    Print,
}

impl Stage {
    /// The stage's name, as `ASAMALAR.md` calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Preview => "B2",
            Self::Groups => "B3",
            Self::Rulers => "B4",
            Self::Save => "B5",
            Self::Print => "B6",
        }
    }
}

/// Whether a command works now, or which stage brings it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Availability {
    /// The command works now.
    Ready,
    /// The command arrives with this stage.
    Stage(Stage),
}

impl Availability {
    /// Whether the command can be invoked now.
    #[must_use]
    pub fn ready(self) -> bool {
        matches!(self, Self::Ready)
    }
}

impl Action {
    /// The text the menu entry or tooltip shows.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Save => "Save...",
            Self::Print => "Print...",
            Self::AddPictures => "Add Pictures...",
            Self::OpenOutputFolder => "Open Output Folder",
            Self::Close => "Close",
            Self::Settings => "Settings...",
            Self::Exit => "Exit",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::CopyScan => "Copy Scan",
            Self::DeleteSelected => "Delete Selected Scans",
            Self::Prescan => "Prescan",
            Self::ScanCropBox => "Scan Crop Box",
            Self::Abort => "Abort",
            Self::FindOriginals => "Find Originals",
            Self::WholeBed => "Whole Bed",
            Self::FindScanners => "Find Scanners",
            Self::FitToWindow => "Fit to Window",
            Self::ActualSize => "Actual Size (1:1)",
            Self::ShowPreview => "Show Preview",
            Self::ShowCoordinateRulers => "Show Coordinate Rulers",
            Self::About => "About Scan+",
            Self::SelectTool => "Select",
            Self::HoldTool => "Hold",
            Self::MeasureTool => "Measure",
            Self::StraightenTool => "Straighten",
            Self::RotateRight => "Rotate right, 90 degrees clockwise",
            Self::RotateLeft => "Rotate left, 90 degrees counter-clockwise",
            Self::FlipHorizontal => "Flip left to right",
            Self::FlipVertical => "Flip top to bottom",
            Self::SelectAllCards => "Select all",
            Self::SelectNoneCards => "Select none",
        }
    }

    /// The line shown while the mouse rests on the entry.
    #[must_use]
    pub fn tip(self) -> &'static str {
        match self {
            Self::SelectTool => "Select mode: dragging draws the crop box",
            Self::HoldTool => "Hold mode: dragging moves the picture (also: hold Ctrl)",
            Self::MeasureTool => "Measure: drag on a scan to lay a ruler on it",
            Self::StraightenTool => "Straighten: drag along a line of a scan to turn it level",
            Self::FitToWindow => "Fit to window (Ctrl+0)",
            Self::RotateRight => "Rotate right, 90 degrees clockwise (Ctrl+R)",
            Self::RotateLeft => "Rotate left, 90 degrees counter-clockwise (Ctrl+Shift+R)",
            Self::FlipHorizontal => "Flip left to right (Ctrl+L)",
            Self::FlipVertical => "Flip top to bottom (Ctrl+Shift+L)",
            Self::Undo => "Undo (Ctrl+Z)",
            Self::Redo => "Redo (Ctrl+Y)",
            Self::FindScanners => "Find scanners again",
            Self::SelectAllCards => "Select all: tick every listed card, mothers too",
            Self::SelectNoneCards => "Select none: untick every scan",
            other => other.label(),
        }
    }

    /// What the mouse resting on a command shows: what it does, or which stage brings it.
    #[must_use]
    pub fn hover_tip(self) -> String {
        match self.availability() {
            Availability::Ready => self.tip().to_owned(),
            Availability::Stage(stage) => {
                format!("{} — comes with stage {}", self.tip(), stage.name())
            }
        }
    }

    /// The FatCow icon this command is drawn with (ScanIt's own file name).
    #[must_use]
    pub fn icon(self) -> Option<&'static str> {
        Some(match self {
            Self::Save => "diskette",
            Self::Print => "printer",
            Self::AddPictures => "add",
            Self::OpenOutputFolder => "folder_explorer",
            Self::Close => "cross",
            Self::Settings => "setting_tools",
            Self::Undo => "arrow_undo",
            Self::Redo => "arrow_redo",
            Self::CopyScan => "page_copy",
            Self::DeleteSelected => "bin",
            Self::Prescan | Self::ScanCropBox => "scanner",
            Self::Abort => "cancel",
            Self::FindOriginals => "transform_crop",
            Self::FindScanners => "arrow_refresh",
            Self::FitToWindow => "zoom_fit",
            Self::About => "information",
            Self::SelectTool => "cursor",
            Self::HoldTool => "hand",
            Self::MeasureTool => "ruler",
            Self::StraightenTool => "transform_rotate",
            Self::RotateRight => "arrow_rotate_clockwise",
            Self::RotateLeft => "arrow_rotate_anticlockwise",
            Self::FlipHorizontal => "shape_flip_horizontal",
            Self::FlipVertical => "shape_flip_vertical",
            Self::SelectAllCards => "check_boxes",
            Self::SelectNoneCards => "check_box_uncheck",
            Self::Exit
            | Self::WholeBed
            | Self::ActualSize
            | Self::ShowPreview
            | Self::ShowCoordinateRulers => {
                return None;
            }
        })
    }

    /// Which stage brings the command, or that it is here. `FindScanners` and `Exit` are the
    /// only commands a bare shell can actually carry out; everything else is greyed out,
    /// saying in its tooltip which stage brings it.
    #[must_use]
    pub fn availability(self) -> Availability {
        match self {
            Self::FindScanners | Self::Exit => Availability::Ready,
            Self::Save
            | Self::AddPictures
            | Self::OpenOutputFolder
            | Self::CopyScan
            | Self::DeleteSelected
            | Self::Close => Availability::Stage(Stage::Groups),
            Self::Print => Availability::Stage(Stage::Print),
            Self::Settings => Availability::Stage(Stage::Save),
            Self::Prescan
            | Self::Abort
            | Self::FindOriginals
            | Self::WholeBed
            | Self::FitToWindow
            | Self::ActualSize
            | Self::ShowCoordinateRulers
            | Self::SelectTool
            | Self::HoldTool => Availability::Ready,
            // these act on a scan or a group, which do not exist until B3
            Self::Undo
            | Self::Redo
            | Self::ScanCropBox
            | Self::ShowPreview
            | Self::RotateRight
            | Self::RotateLeft
            | Self::FlipHorizontal
            | Self::FlipVertical
            | Self::SelectAllCards
            | Self::SelectNoneCards => Availability::Stage(Stage::Groups),
            Self::MeasureTool | Self::StraightenTool => Availability::Stage(Stage::Rulers),
            // no dialog window exists yet to show it in (FormDialog comes with B5)
            Self::About => Availability::Stage(Stage::Save),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_has_a_non_empty_label() {
        for action in [
            Action::Save,
            Action::Print,
            Action::AddPictures,
            Action::OpenOutputFolder,
            Action::Close,
            Action::Settings,
            Action::Exit,
            Action::Undo,
            Action::Redo,
            Action::CopyScan,
            Action::DeleteSelected,
            Action::Prescan,
            Action::ScanCropBox,
            Action::Abort,
            Action::FindOriginals,
            Action::WholeBed,
            Action::FindScanners,
            Action::FitToWindow,
            Action::ActualSize,
            Action::ShowPreview,
            Action::ShowCoordinateRulers,
            Action::About,
            Action::SelectTool,
            Action::HoldTool,
            Action::MeasureTool,
            Action::StraightenTool,
            Action::RotateRight,
            Action::RotateLeft,
            Action::FlipHorizontal,
            Action::FlipVertical,
            Action::SelectAllCards,
            Action::SelectNoneCards,
        ] {
            assert!(!action.label().is_empty());
            assert!(!action.tip().is_empty());
        }
    }

    #[test]
    fn find_scanners_exit_and_the_b2_commands_are_ready() {
        assert_eq!(Action::FindScanners.availability(), Availability::Ready);
        assert_eq!(Action::Exit.availability(), Availability::Ready);
        assert_eq!(Action::Prescan.availability(), Availability::Ready);
        assert_eq!(Action::Abort.availability(), Availability::Ready);
        assert!(matches!(
            Action::About.availability(),
            Availability::Stage(_)
        ));
        // these need a scan or a group to act on, which arrive with B3
        assert!(matches!(
            Action::ScanCropBox.availability(),
            Availability::Stage(Stage::Groups)
        ));
    }
}
