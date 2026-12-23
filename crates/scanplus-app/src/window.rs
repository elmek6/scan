//! What the window shows, as plain data ([`MainWindow`]), and what the person can tell it
//! ([`Message`]). The logic (`desk`, `events`) writes the first and answers the second; the view
//! modules (`sideview`, `cardview`, `paneview`, `saveview`, `printview`, `popups`)
//! only draw the first and send the second.

use iced::widget::image::Handle;

use crate::action::Action;
use crate::cropbox::Pointer;
use crate::pane::Pane;
use crate::sections::Part;
use crate::sheetview::SheetView;

/// One line of a menu.
#[derive(Debug, Clone, Default)]
pub struct MenuSlot {
    /// The text; a tab stands before the shortcut.
    pub title: String,
    /// Whether it can be chosen.
    pub enabled: bool,
    /// Its icon.
    pub icon: Option<Handle>,
    /// The command it carries out (menu bar only).
    pub command: Option<Action>,
    /// A dividing line instead of a command.
    pub separator: bool,
}

/// A menu of the menu bar.
#[derive(Debug, Clone, Default)]
pub struct BarMenu {
    /// Its title.
    pub title: &'static str,
    /// Its lines.
    pub items: Vec<MenuSlot>,
}

/// One line of a resolution menu: a header, or a resolution that can be chosen.
#[derive(Debug, Clone, Default)]
pub struct DpiSlot {
    /// The text.
    pub title: String,
    /// Whether it can be chosen.
    pub enabled: bool,
    /// Shown bold.
    pub bold: bool,
    /// The current choice, ticked.
    pub checked: bool,
}

/// One place on a toolbar.
#[derive(Debug, Clone, Default)]
pub struct ToolItem {
    /// The command; `None` is a dividing line.
    pub action: Option<Action>,
    /// The note under the mouse.
    pub tip: String,
    /// Whether it can be pressed.
    pub enabled: bool,
    /// Shown pressed (the tool in use).
    pub on: bool,
    /// Its icon.
    pub icon: Option<Handle>,
    /// A small arrow beside the icon opens the button's own menu.
    pub menu: bool,
}

/// The label above the middle of a ruler: its ends as parts (0..1) of the picture's size.
#[derive(Debug, Clone, Default)]
pub struct RulerTag {
    /// First end, across.
    pub x1: f32,
    /// First end, down.
    pub y1: f32,
    /// Second end, across.
    pub x2: f32,
    /// Second end, down.
    pub y2: f32,
    /// The words.
    pub text: String,
    /// The chosen ruler (blue).
    pub chosen: bool,
}

/// One line of the card list: the line between two groups, or a card.
#[derive(Debug, Clone, Default)]
pub struct CardItem {
    /// The line between two groups.
    pub separator: bool,
    /// A group's own prescan or full scan: bigger and tinted.
    pub mother: bool,
    /// The name under the picture.
    pub name: String,
    /// The note under the mouse.
    pub tip: String,
    /// Its check box.
    pub ticked: bool,
    /// Shown in the middle.
    pub selected: bool,
    /// Not saved yet (its name is slanted).
    pub unsaved: bool,
    /// A mother made by a full scan (its + cuts instead of scanning again).
    pub full: bool,
    /// The small picture.
    pub picture: Option<Handle>,
}

/// One scan on the Print window's sheet, in the preview's pixels, turned for the paper already.
#[derive(Debug, Clone)]
pub struct PreviewItem {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
    /// The picture.
    pub picture: Handle,
}

/// A rectangle in logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Area {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// The pop-up menu that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    /// A menu of the menu bar, by its place.
    Bar(usize),
    /// The resolutions of the Prescan bar (its bottom edge stands at the given place).
    Prescan,
    /// The menu of the card on this line.
    Card(usize),
    /// The resolutions of the + of the card on this line.
    Add(usize),
    /// A menu the logic filled: a tool's arrow, the angles of a drawn line.
    Tool,
    /// The sizes of the zoom button (its bottom edge stands at the given place).
    Zoom,
}

/// A whole-number box, so that what is being typed in it is kept until it is a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinId {
    /// The Save page's JPEG quality.
    SaveQuality,
    /// The Settings' JPEG quality.
    SettingsQuality,
    /// Gamma, in hundredths.
    Gamma,
    /// First scan to print.
    PrintFirst,
    /// Last scan to print.
    PrintLast,
    /// Copies.
    PrintCopies,
}

impl SpinId {
    /// The smallest and the largest number it takes.
    #[must_use]
    pub fn range(self, window: &MainWindow) -> (i32, i32) {
        match self {
            Self::SaveQuality | Self::SettingsQuality => (10, 100),
            Self::Gamma => (20, 500),
            Self::PrintFirst | Self::PrintLast => (1, window.print_count.max(1)),
            Self::PrintCopies => (1, 999),
        }
    }

    /// The number it holds.
    #[must_use]
    pub fn value(self, window: &MainWindow) -> i32 {
        match self {
            Self::SaveQuality => window.save_quality,
            Self::SettingsQuality => window.settings_quality,
            Self::Gamma => (window.gamma * 100.0).round() as i32,
            Self::PrintFirst => window.print_first,
            Self::PrintLast => window.print_last,
            Self::PrintCopies => window.print_copies,
        }
    }
}

/// A number of the Print window that is typed with its decimals and has arrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintNumber {
    /// The percentage of the scaling.
    Percent,
    /// Position X, mm.
    X,
    /// Position Y, mm.
    Y,
}

/// A box of the Crop section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropField {
    /// X offset.
    X,
    /// Y offset.
    Y,
    /// Width.
    W,
    /// Height.
    H,
}

/// A button of the mouse on the middle view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    /// The left one.
    Left,
    /// The middle one (it moves the picture).
    Middle,
}

/// What the mouse did on the middle view; places are in pixels of the view, its ruler bands
/// included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaneEvent {
    /// The view has this size now.
    Resized(f32, f32),
    /// A button went down.
    Press(MouseButton, f32, f32),
    /// The mouse moved.
    Moved(f32, f32),
    /// A button went up.
    Release(MouseButton, f32, f32),
    /// Second quick press of the left button.
    Double,
    /// The wheel turned this many notches (up is more than 0).
    Wheel(f32, f32, f32),
}

/// A bar between two columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Splitter {
    /// Between the settings column and the middle.
    Left,
    /// Between the middle and the cards.
    Right,
}

/// What is dragged by the mouse outside the middle view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    /// A column's edge: where the mouse and the width were.
    Splitter(Splitter, f32, f32),
    /// The card on this line: where the mouse was; `moved` once it went far enough.
    Card {
        /// The card's line.
        index: usize,
        /// Where the mouse went down, in the window.
        from: f32,
        /// It is really dragged, not just clicked.
        moved: bool,
    },
}

/// What the person can tell the window.
#[derive(Debug, Clone)]
pub enum Message {
    /// Nothing to do (a layer that only swallows the mouse).
    Nothing,
    /// A command, from a menu or a button.
    Command(Action),
    /// Work for the window's own thread waits (`later`).
    Wake,

    // menus
    /// A title of the menu bar was pressed.
    BarPressed(usize),
    /// The mouse came over a title of the menu bar.
    BarHovered(usize),
    /// Open this menu (it opens where it belongs, or at the mouse).
    OpenPopup(Popup),
    /// The arrow of this tool button was pressed.
    ToolMenu(Action),
    /// A line of the open menu was chosen.
    PopupPicked(usize),
    /// The mouse is on this line of the open menu (`None`: it left the lines).
    PopupHovered(Option<usize>),
    /// Something outside the menu was pressed.
    ClosePopup,

    // the settings column
    /// Another scanner.
    Device(usize),
    /// The refresh button, or the warning that resets a stuck scanner.
    RefreshDevices,
    /// Another mode.
    Mode(usize),
    /// Open or close a section.
    Section(Part),
    /// The Descreen box.
    Descreen(bool),
    /// Another way to sharpen.
    Sharpen(usize),
    /// Another crop size.
    CropSize(usize),
    /// Something was typed in a crop box field.
    CropTyped(CropField, String),
    /// Another colour balance.
    Balance(usize),
    /// The Auto levels box.
    AutoLevels(bool),
    /// The brightness slider.
    Brightness(i32),
    /// The contrast slider.
    Contrast(i32),
    /// The black/white threshold slider.
    Threshold(i32),
    /// The Negative box.
    Invert(bool),
    /// The Reset colors button.
    ResetColors,
    /// The Prescan / Scan / Abort button.
    PrescanPressed,

    // whole-number boxes
    /// Something was typed in a whole-number box.
    SpinTyped(SpinId, String),
    /// An arrow of a whole-number box (+1 or -1).
    SpinStep(SpinId, i32),

    // the middle
    /// The mouse on the view.
    Pane(PaneEvent),
    /// The + in the middle of the crop box.
    CropPlus,
    /// The zoom button: 1:1, or back.
    ZoomPressed,

    // the cards
    /// Another group in the drop-down.
    Group(usize),
    /// The mouse went down on the card of this line.
    CardPressed(usize),
    /// The check box of a card.
    CardTicked(usize, bool),
    /// The cross of a card.
    CardRemove(usize),
    /// The + of a mother.
    CardAdd(usize),
    /// The list was scrolled this far down (px).
    CardsScrolled(f32),

    // the columns
    /// The mouse went down on a bar between two columns.
    SplitterPressed(Splitter),

    // the Save page
    /// Another tab.
    SaveTab(usize),
    /// One PDF for all.
    SavePdfOne(bool),
    /// One TIFF for all.
    SaveTiffOne(bool),
    /// Another TIFF compression.
    SaveTiff(usize),
    /// The folder was typed.
    SaveFolder(String),
    /// The folder button.
    SaveBrowse,
    /// Save.
    SaveGo,
    /// Save As.
    SaveAs,
    /// Cancel.
    SaveCancel,

    // Settings and the number question
    /// Keep the last resolution.
    SettingsRemember(bool),
    /// The folder was typed.
    SettingsFolder(String),
    /// Another TIFF compression.
    SettingsTiff(usize),
    /// The ruler percentage was typed.
    SettingsPercent(String),
    /// The folder button.
    SettingsBrowse,
    /// OK (`true`) or Cancel.
    SettingsDone(bool),
    /// The number was typed.
    NumberText(String),
    /// OK (`true`) or Cancel.
    NumberDone(bool),

    // the Print window
    /// Another printer.
    Printer(usize),
    /// Properties...
    PrinterProperties,
    /// Which scans: all, ticked, current, from-to.
    PrintRange(i32),
    /// Reverse order.
    PrintReverse(bool),
    /// All, odd or even scans.
    PrintSubset(usize),
    /// Collate.
    PrintCollate(bool),
    /// Another scaling.
    PrintScale(usize),
    /// The percentage was typed.
    PrintPercent(String),
    /// Scans on a sheet.
    PrintArrange(usize),
    /// Page Rotate.
    PrintRotate(usize),
    /// Auto-Rotate.
    PrintAutoRotate(bool),
    /// Auto-Center.
    PrintAutoCenter(bool),
    /// Position X was typed.
    PrintX(String),
    /// Position Y was typed.
    PrintY(String),
    /// An arrow of such a box: one up (1) or down (-1).
    PrintNudge(PrintNumber, i32),
    /// Another resolution.
    PrintResolution(usize),
    /// Print What.
    PrintWhat(usize),
    /// First (0), previous (1), next (2), last (3) sheet.
    SheetStep(i32),
    /// The mouse went down on the sheet preview, at preview pixels.
    SheetPressed(f32, f32),
    /// The mouse moved over the sheet preview, at preview pixels.
    SheetMoved(f32, f32),
    /// The button went up.
    SheetReleased,
    /// The mouse was pressed and let go on the preview without moving, at preview pixels.
    SheetClicked(f32, f32),
    /// The wheel turned over the preview.
    SheetWheel(f32),
    /// Another magnification of the preview, by its line in the list.
    SheetZoom(usize),
    /// Cancel in the window that shows how far the printing is.
    PrintStop,
    /// Print (`true`) or Cancel.
    PrintDone(bool),

    // the window itself
    /// The mouse moved (window pixels); sent while something is dragged.
    MouseMoved(f32, f32),
    /// The left button went up while something is dragged.
    MouseReleased,
    /// Shift, Ctrl or Alt went down or up.
    Modifiers(iced::keyboard::Modifiers),
    /// A key no box took.
    Key(iced::keyboard::Key, iced::keyboard::Modifiers),
    /// The next step of the crop box's marching ants.
    Ants,
    /// The window has this size.
    Sized(f32, f32),
    /// The screen's scale.
    Rescaled(f32),
    /// The window is there: put it in its place (with the screen's scale).
    Opened(f32),
    /// The close button.
    CloseRequested,
}

/// Everything the window shows.
#[derive(Debug, Default)]
#[allow(missing_docs)] // the names say it: they are the controls' own
pub struct MainWindow {
    // menus and toolbars
    pub menus: Vec<BarMenu>,
    pub tools: Vec<ToolItem>,
    pub panel_tools: Vec<ToolItem>,
    pub bottom_tools: Vec<ToolItem>,
    pub popup: Option<Popup>,
    /// Where the open menu stands (for `Prescan` and `Zoom`: its bottom left corner).
    pub popup_at: (f32, f32),
    pub popup_line: Option<usize>,
    pub card_menu_items: Vec<MenuSlot>,
    pub mother_menu_items: Vec<MenuSlot>,
    pub rust_menu_items: Vec<MenuSlot>,
    pub add_dpi_items: Vec<DpiSlot>,
    pub prescan_menu_items: Vec<DpiSlot>,

    // the settings column
    pub device_items: Vec<String>,
    pub device_index: usize,
    pub device_note: String,
    pub device_trouble: bool,
    pub mode_items: Vec<String>,
    pub mode_index: usize,
    pub filter_opened: bool,
    pub descreen: bool,
    pub sharpen_items: Vec<String>,
    pub sharpen_index: usize,
    pub crop_opened: bool,
    pub crop_size_items: Vec<String>,
    pub crop_size_index: usize,
    pub crop_x: String,
    pub crop_y: String,
    pub crop_w: String,
    pub crop_h: String,
    pub crop_info: String,
    pub color_opened: bool,
    pub balance_items: Vec<String>,
    pub balance_index: usize,
    pub auto_levels: bool,
    pub black_clip: f32,
    pub white_clip: f32,
    pub brightness: i32,
    pub contrast: i32,
    pub gamma: f32,
    pub threshold: i32,
    pub invert: bool,
    pub prescan_label: String,
    pub prescan_tip: String,
    pub prescan_enabled: bool,
    pub prescan_menu_enabled: bool,
    pub left_width: f32,

    // the middle
    pub pane: Pane,
    pub view_label: String,
    pub view_image: Option<Handle>,
    pub ruler_tags: Vec<RulerTag>,
    pub has_image: bool,
    pub crop_draggable: bool,
    /// The Hold tool: a drag moves the picture.
    pub view_hold: bool,
    pub show_crop: bool,
    /// The crop box as shown, in mm.
    pub crop_x_mm: f32,
    pub crop_y_mm: f32,
    pub crop_w_mm: f32,
    pub crop_h_mm: f32,
    /// The + in the middle of the crop box: its icon, and its card's line.
    pub crop_add_icon: Option<Handle>,
    pub crop_add_card: Option<usize>,
    /// The mouse pointer the crop box wants.
    pub crop_pointer: Option<Pointer>,
    /// The step of the marching ants, 0 to 7.
    pub ants: u8,

    // the cards
    pub group_items: Vec<String>,
    pub group_index: usize,
    pub group_enabled: bool,
    pub cards: Vec<CardItem>,
    pub cards_locked: bool,
    pub cards_adding: bool,
    pub cards_scroll: f32,
    /// The list is to be scrolled by this much (px): a card is dragged near its edge.
    pub cards_scroll_by: f32,
    pub right_width: f32,
    pub drag: Option<Drag>,
    /// How far the dragged card is from its place.
    pub card_shift: f32,

    // the status bar
    pub size_text: String,
    pub status_text: String,
    pub scanner_stuck: bool,
    pub progress_visible: bool,
    pub progress_fraction: f32,

    // the number question
    pub number_visible: bool,
    pub number_title: String,
    pub number_label: String,
    pub number_text: String,

    // the Save page
    pub save_visible: bool,
    pub save_which: String,
    pub save_tab: usize,
    pub save_pdf_one: bool,
    pub save_tiff_one: bool,
    pub save_quality: i32,
    pub tiff_items: Vec<String>,
    pub save_tiff_index: usize,
    pub save_folder: String,
    pub save_files_label: String,
    pub save_files: Vec<String>,
    pub save_as_enabled: bool,

    // Settings
    pub settings_visible: bool,
    pub settings_remember: bool,
    pub settings_folder: String,
    pub settings_quality: i32,
    pub settings_tiff: usize,
    pub settings_percent: String,

    // the Print window
    pub print_visible: bool,
    pub printer_items: Vec<String>,
    pub printer_index: usize,
    pub printer_status: String,
    pub printer_type: String,
    pub print_all_label: String,
    pub print_ticked_label: String,
    pub print_ticked_enabled: bool,
    pub print_current_label: String,
    pub print_current_enabled: bool,
    /// 0 all, 1 ticked, 2 current, 3 from-to.
    pub print_range: i32,
    pub print_first: i32,
    pub print_last: i32,
    pub print_count: i32,
    /// 0 all, 1 odd, 2 even.
    pub subset_index: usize,
    pub print_reverse: bool,
    pub print_copies: i32,
    pub print_collate: bool,
    /// The last line is "Custom percentage"; `print_percent` is typed under the list.
    pub scale_items: Vec<String>,
    pub scale_index: usize,
    pub print_percent: String,
    pub arrange_items: Vec<String>,
    pub arrange_index: usize,
    pub rotate_items: Vec<String>,
    pub rotate_index: usize,
    pub print_auto_rotate: bool,
    pub print_auto_center: bool,
    pub print_pos_x: String,
    pub print_pos_y: String,
    pub resolution_items: Vec<String>,
    pub resolution_index: usize,
    pub resolution_enabled: bool,
    pub what_index: usize,
    /// The sheet and its printable part, in the preview's pixels.
    pub paper: Area,
    pub printable: Area,
    pub preview_items: Vec<PreviewItem>,
    pub paper_w_label: String,
    pub paper_h_label: String,
    pub sheet_label: String,
    pub sheet_back_enabled: bool,
    pub sheet_on_enabled: bool,
    pub print_scan_info: String,
    pub print_paper_info: String,
    pub print_ok_enabled: bool,
    /// What the printer refused, shown in the window.
    pub print_error: String,
    /// The sheets are being sent to the printer.
    pub printing: bool,
    /// How the sheet preview is looked at.
    pub sheet_view: SheetView,
    /// Where the sheet preview was pressed; while it is pushed, where the mouse was last.
    pub sheet_drag: Option<(f32, f32)>,

    // the window itself
    pub width: f32,
    pub height: f32,
    pub scale_factor: f32,
    pub modifiers: iced::keyboard::Modifiers,
    /// The whole-number box being typed in, and what it says so far.
    pub typing: Option<(SpinId, String)>,
    /// The number question has just opened: its box wants the keyboard.
    pub focus_number: bool,
    /// The program should end.
    pub quit: bool,
}

impl MainWindow {
    /// The window before anything is known.
    #[must_use]
    pub fn new() -> Self {
        Self {
            prescan_label: "Prescan".to_owned(),
            save_files_label: "Files:".to_owned(),
            group_items: vec!["No prescan yet".to_owned()],
            save_pdf_one: true,
            save_quality: 90,
            settings_quality: 90,
            print_percent: "100".to_owned(),
            show_crop: true,
            cards_adding: true,
            left_width: 250.0,
            right_width: 210.0,
            width: 1300.0,
            height: 820.0,
            scale_factor: 1.0,
            gamma: 1.0,
            pane: Pane::new(),
            ..Self::default()
        }
    }

    /// The crop box on the middle view, in the view's pixels.
    #[must_use]
    pub fn crop_area(&self) -> Area {
        let (kx, ky) = self.pane.px_per_mm();
        let (x, y) = self.pane.origin();
        Area {
            x: x + self.crop_x_mm * kx,
            y: y + self.crop_y_mm * ky,
            w: (self.crop_w_mm * kx).max(1.0),
            h: (self.crop_h_mm * ky).max(1.0),
        }
    }

    /// The round + in the middle of the crop box, when there is one and the box is big enough.
    #[must_use]
    pub fn plus_area(&self) -> Option<Area> {
        let crop = self.crop_area();
        (self.has_image
            && self.show_crop
            && self.crop_add_card.is_some()
            && crop.w >= 64.0
            && crop.h >= 64.0)
            .then(|| Area {
                x: crop.x + crop.w / 2.0 - 20.0,
                y: crop.y + crop.h / 2.0 - 20.0,
                w: 40.0,
                h: 40.0,
            })
    }

    /// Whether the scan on the sheet can be placed by hand: not centred, alone on its sheet.
    #[must_use]
    pub fn print_free(&self) -> bool {
        !self.print_auto_center && self.arrange_index == 0
    }

    /// Whether a window that takes the keyboard lies over everything.
    #[must_use]
    pub fn covered(&self) -> bool {
        self.number_visible || self.settings_visible || self.print_visible || self.printing
    }
}
