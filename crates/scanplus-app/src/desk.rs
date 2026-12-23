//! What the window does: carries the person's commands to the modules that hold the meaning
//! (`action`, `menu`, `toolbar`, `scan`, `session`, `saving`, `store`) and writes what they hold
//! into [`MainWindow`], which the view modules draw. It follows ScanIt's own `main_window.py`
//! closely, method by method.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::widget::image::Handle;
use iced::window::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
    Win32WindowHandle, WindowHandle,
};
use scanplus_core::model::{
    BackendKind, Capabilities, ColorMode, DeviceInfo, Rect, Source, dpi_text,
};
use scanplus_core::output::{FileType, TiffCompression, free_path};
use scanplus_core::process::{Adjustments, CLOCKWISE, ColorBalance, Rotation, Sharpen, oriented};
use scanplus_core::process::{angled_size, normal_angle, reangled, turn_to};
use scanplus_core::rulers::{Ruler, RulerKind, Turn};
use scanplus_core::session::{ScanSettings, estimated_size, stamp_name};
use scanplus_device::{Backend, CanonBackend, DemoBackend, ScanError, ScanProgress, Scanner};
use scanplus_raster::Mark;
use scanplus_raster::Picture;
use scanplus_settings::Setting;

use crate::action::{Action, Availability};
use crate::clock;
use crate::cropbox::{self, CropDrag, Grip, Shown};
use crate::gesture::{Gestures, Outcome, PressMode};
use crate::icons::icon;
use crate::keep;
use crate::keymap::{self, Key, Mods, Named};
use crate::later;
use crate::menu::{self, CardCommand};
use crate::placement::{self, Place};
use crate::printjob::{
    DevField, DevMode, PrintForm, PrintPage, RESOLUTIONS, ROTATIONS, Raster, ScaleChoice,
    arrange_label, rotation_label,
};
use crate::render;
use crate::savepage::{self, SaveForm, SaveTab, SaveTarget, SettingsForm, TIFF_ALL};
use crate::saving::{self, SaveChoice, SaveOptions};
use crate::scan::{self, DpiMenuLine, PrescanMode};
use crate::scanjob::ScanJob;
use crate::sections::{CropSize, Part};
use crate::session::{
    BatchKey, CardKey, Change, FilterChange, Oriented, PreviewInfo, Row, ScanKey, Session,
};
use crate::sheetview::{self, SheetView};
use crate::store::Store;
use crate::sysclip;
use crate::toolbar;
use crate::window::{
    Area, BarMenu, CardItem, DpiSlot, MainWindow, MenuSlot, Popup, PreviewItem, RulerTag, ToolItem,
};
use crate::winprint::{self, Caps};

const FOLDER: &str = "Scan+";
const LOG_FILE: &str = "scanplus.log";
/// The bed used before any scanner has been opened (A4-ish, ScanIt's own fallback).
const FALLBACK_BED: (f64, f64) = (216.0, 297.0);
/// A status bar message stays this long, in ms (ScanIt's own usual `showMessage` timeout).
const SAY_MS: u64 = 6000;
/// The Color section's changes are shown after this pause, in ms (ScanIt's own
/// `refresh_display_later`), so dragging a slider does not redo the preview at every step.
const ADJUST_DELAY_MS: u64 = 120;
/// How far a dragged card moves to pass one card of its group: a scan card's height and the
/// list's spacing (`cardview`).
const CARD_STEP_PX: f32 = 130.0 + 50.0 + 8.0;

/// Writes one line to `%LOCALAPPDATA%\Scan+\scanplus.log`, creating the folder if needed.
/// A log that cannot be written is not a reason to stop the program.
pub fn log_line(text: &str) {
    let Some(base) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let folder = PathBuf::from(base).join(FOLDER);
    if std::fs::create_dir_all(&folder).is_err() {
        return;
    }
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join(LOG_FILE))
    {
        let _ = writeln!(file, "{text}");
    }
}

/// The main window's title, which is also how its place is found (`app`).
pub const WINDOW_TITLE: &str = "Scan+";

/// The size the window opens at when none was kept.
const PREFERRED: (f64, f64) = (1300.0, 820.0);

/// How narrow and how wide a side column may be.
pub const COLUMN: (f32, f32) = (160.0, 500.0);

/// Which drag tool the view responds to: Select draws, moves and resizes the crop box (or, on a
/// scan, chooses and moves rulers); Hold drags the picture in the view; Measure lays rulers;
/// Straighten draws the line to turn by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Hold,
    Measure,
    Straighten,
}

/// How near a ruler's end point a click grabs it, in screen pixels (ScanIt's own `GRAB`).
const GRAB: f64 = 8.0;

/// A line of a menu Rust opened (a tool's arrow, the angles of a drawn line).
#[derive(Debug, Clone, Copy, PartialEq)]
enum MenuCommand {
    /// A title line: nothing to do.
    Title,
    /// The plain ruler, or the Percentage of the settings when it is not 100 %.
    CalibrateRuler,
    /// Any Percentage, typed.
    CalibratePercent,
    /// Draw a line of known distance, then type that distance.
    ResizeToRuler,
    /// The scan straight again.
    UndoStraighten,
    /// Type how far the scan is turned.
    TurnBy,
    /// The drawn line should point at this angle.
    PointAt(f64),
    /// Type the angle the drawn line should point at.
    CustomAngle,
}

/// What the number question is about.
#[derive(Debug, Clone, Copy, PartialEq)]
enum NumberAsk {
    /// A ruler's Percentage.
    Percentage,
    /// The real distance of the drawn line.
    Distance { key: ScanKey, now_mm: f64 },
    /// How far to turn the scan, in all.
    TurnBy { key: ScanKey },
    /// The angle the drawn line should point at.
    PointAt { key: ScanKey, line_angle: f64 },
}

/// What the running scan is for: a new group (a prescan or full scan of the whole bed), or a
/// scan of the crop box added to a group.
#[derive(Debug, Clone, Copy)]
enum JobKind {
    Preview {
        full: bool,
        settings: ScanSettings,
    },
    Scan {
        settings: ScanSettings,
        batch: Option<BatchKey>,
    },
}

/// What the middle view was last drawn from, so drawing it again is skipped when nothing it
/// shows has changed (a correction of a 1600 px picture is not free).
#[derive(Debug, Clone, PartialEq)]
enum ViewSig {
    Empty,
    Preview(BatchKey, Adjustments),
    Scan(ScanKey, Adjustments, usize, (u32, u32)),
}

/// Everything about the running session that the window does not draw.
pub struct AppState {
    pub store: Store,
    pub capabilities: Option<Capabilities>,
    device_info: Option<DeviceInfo>,
    pub crop: Rect,
    /// The crop box being dragged on the preview.
    pub crop_drag: Option<CropDrag>,
    pub mode: PrescanMode,
    /// The resolution a prescan's crop box is scanned again at (ScanIt's own `scan_dpi`).
    scan_dpi: u32,
    job: Option<ScanJob>,
    job_kind: Option<JobKind>,
    tool: Tool,
    pub session: Session,
    /// How the preview and the next scans are turned (ScanIt's own `rotation`, `mirror`).
    rotation: Rotation,
    mirror: bool,
    /// What the Filter section showed last, to tell which of its settings was changed.
    filter_shown: (bool, Sharpen),
    folder: PathBuf,
    /// The Print window while it is open.
    print: Option<PrintState>,
    /// The cards the open Save page saves; `None` while it is closed.
    pub save_target: Option<SaveTarget>,
    view: Option<ViewSig>,
    /// The shown scan, finished at the view's size, before its rulers are drawn in.
    view_base: Option<Arc<Picture>>,
    /// Screen pixels per pixel of [`AppState::view_base`], as the view last said.
    view_scale: f64,
    /// The mouse on the shown scan.
    pub gestures: Gestures,
    /// Shift was held as the mouse last moved (or when the button went down).
    shift: bool,
    /// The next line drawn is for Resize Picture to Ruler.
    resize_line: bool,
    /// The calibration new rulers get (ScanIt's own `scan_view.new_ruler`).
    new_ruler: Ruler,
    /// The Percentage of the settings (ScanIt's own `ruler_percent`).
    ruler_percent: f64,
    /// A scan failed and the scanner stayed silent: the status bar shows a warning that
    /// resets it.
    scanner_stuck: bool,
    /// The scanners are being reset (off the UI thread).
    resetting: bool,
    /// The lines of the menu Rust opened last.
    rust_menu: Vec<MenuCommand>,
    /// The view shows the scan turned as a line of the angle menu would turn it, not as it is.
    angle_shown: bool,
    /// The number question open now.
    number: Option<NumberAsk>,
}

impl AppState {
    /// How the preview shows the bed: turned and mirrored as new scans will be.
    pub fn shown(&self) -> Shown {
        let bed = self.bed();
        Shown {
            bed: (bed.w, bed.h),
            turns: CLOCKWISE
                .iter()
                .position(|r| *r == self.rotation)
                .unwrap_or(0),
            mirror: self.mirror,
        }
    }

    pub fn bed(&self) -> Rect {
        self.capabilities.as_ref().map_or_else(
            || Rect::new(0.0, 0.0, FALLBACK_BED.0, FALLBACK_BED.1),
            Capabilities::bed,
        )
    }

    fn scanner_name(&self) -> String {
        self.device_info
            .as_ref()
            .map(|d| d.name.clone())
            .unwrap_or_default()
    }

    fn save_options(&self) -> SaveOptions {
        SaveOptions {
            folder: self.folder.clone(),
            jpeg_quality: self.store.int(Setting::JpegQuality, 90).clamp(1, 100) as u8,
            tiff_compression: self
                .store
                .text(Setting::TiffCompression)
                .and_then(|t| saving::tiff_from_name(&t))
                .unwrap_or(TiffCompression::Lzw),
        }
    }
}

/// The session, shared with the threads that scan.
pub type SharedState = Arc<Mutex<AppState>>;

/// Locks the session state; a poisoned lock still gives access to the state rather than
/// panicking itself (`AGENTS.md`: never crash). Never held across a dialog: a dialog runs its
/// own message loop, in which another callback may lock again.
pub fn lock(state: &SharedState) -> std::sync::MutexGuard<'_, AppState> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Counts the status bar's messages: an old message's timer must not clear a newer one.
static SAID: AtomicU64 = AtomicU64::new(0);
/// Counts the changes of the Color section: only the last one redraws the preview.
static ADJUSTED: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The card pictures already made for the window, by the address of their `Arc`.
    static CARD_IMAGES: RefCell<HashMap<usize, Handle>> = RefCell::new(HashMap::new());
}

/// Shows `text` in the status bar for a while (ScanIt's own `statusBar().showMessage`).
pub fn say(window: &mut MainWindow, text: &str) {
    text.clone_into(&mut window.status_text);
    let mine = SAID.fetch_add(1, Ordering::Relaxed) + 1;
    later::after(Duration::from_millis(SAY_MS), move |window, _| {
        if SAID.load(Ordering::Relaxed) == mine {
            window.status_text.clear();
        }
    });
}

/// The buttons a question offers.
enum Ask {
    /// Only OK (a message).
    Ok,
    /// Only OK, a message that is not a warning.
    Info,
    /// Yes or No.
    YesNo,
    /// Save (Yes), Discard (No) or Cancel.
    SaveDiscardCancel,
}

/// The answer to a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Yes,
    No,
    Cancel,
}

/// Asks the person something in a window of Windows' own, owned by the main window (so the
/// main window waits for the answer). The state must not be locked while it is open.
fn ask(text: &str, buttons: Ask) -> Answer {
    let rfd_buttons = match buttons {
        Ask::Ok | Ask::Info => rfd::MessageButtons::Ok,
        Ask::YesNo => rfd::MessageButtons::YesNo,
        // Windows' own message box keeps its Yes / No / Cancel: the question says what they do
        Ask::SaveDiscardCancel => rfd::MessageButtons::YesNoCancel,
    };
    let level = match buttons {
        Ask::Ok => rfd::MessageLevel::Warning,
        Ask::Info | Ask::YesNo | Ask::SaveDiscardCancel => rfd::MessageLevel::Info,
    };
    let result = rfd::MessageDialog::new()
        .set_title("Scan+")
        .set_description(text)
        .set_level(level)
        .set_buttons(rfd_buttons)
        .set_parent(&Owner)
        .show();
    match result {
        rfd::MessageDialogResult::Yes | rfd::MessageDialogResult::Ok => Answer::Yes,
        rfd::MessageDialogResult::No => Answer::No,
        rfd::MessageDialogResult::Cancel => Answer::Cancel,
        rfd::MessageDialogResult::Custom(_) => Answer::Cancel,
    }
}

/// The main window as the owner of Windows' own windows, which it then waits for.
struct Owner;

impl HasWindowHandle for Owner {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = placement::window_handle(WINDOW_TITLE).ok_or(HandleError::Unavailable)?;
        // SAFETY: the handle is this program's own main window, which stays until the program
        // ends.
        Ok(unsafe {
            WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(handle)))
        })
    }
}

impl HasDisplayHandle for Owner {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

static DEMO_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// True when the program was started with `--demo`.
fn demo_only() -> bool {
    DEMO_ONLY.load(std::sync::atomic::Ordering::Relaxed)
}

/// `--demo` shows only the demo scanner; otherwise the Canon over direct USB comes first, then
/// the demo scanner (as in ScanIt). WIA is not written yet (`ASAMALAR.md` > Açık kalemler).
fn backends(demo_only: bool) -> Vec<Box<dyn Backend>> {
    let mut list: Vec<Box<dyn Backend>> = Vec::new();
    if !demo_only {
        list.push(Box::new(CanonBackend));
    }
    list.push(Box::new(DemoBackend));
    list
}

// ------------------------------------------------------------------ menus and toolbars

/// A plain-data menu entry built from an [`Action`]: title, whether it works, and the icon.
struct Entry {
    title: String,
    enabled: bool,
    icon: Option<&'static str>,
}

/// An action's entry, further gated by `ready` (whether it can actually run now): a command
/// the interface has not reached yet is never enabled by `ready` alone. Undo and Redo name
/// the step they take (ScanIt's own `update_buttons`).
fn entry_of(action: Action, ready: bool, st: &AppState) -> Entry {
    let step = match action {
        Action::Undo => st.session.undo_step(),
        Action::Redo => st.session.redo_step(),
        _ => None,
    };
    let name = match step {
        Some(change) => format!("{} {}", action.label(), change.label()),
        None => action.label().to_owned(),
    };
    Entry {
        title: match keymap::shortcut_text(action) {
            Some(keys) => format!("{name}\t{keys}"),
            None => name,
        },
        enabled: action.availability() == Availability::Ready && ready,
        icon: action.icon(),
    }
}

/// The lines of a menu of the menu bar: its groups with a dividing line between them.
fn bar_menu(title: &'static str, groups: &[&[Action]], state: &AppState) -> BarMenu {
    let mut items = Vec::new();
    for group in groups {
        if !items.is_empty() {
            items.push(MenuSlot {
                separator: true,
                ..MenuSlot::default()
            });
        }
        items.extend(group.iter().map(|&action| {
            let entry = entry_of(action, runtime_ready(action, state), state);
            MenuSlot {
                title: entry.title,
                enabled: entry.enabled,
                icon: entry.icon.and_then(icon),
                command: Some(action),
                separator: false,
            }
        }));
    }
    BarMenu { title, items }
}

fn card_menu_slots(commands: &[CardCommand], busy: bool) -> Vec<MenuSlot> {
    commands
        .iter()
        .map(|&c| MenuSlot {
            title: c.label().to_owned(),
            enabled: c.availability() == Availability::Ready
                && !(busy && matches!(c, CardCommand::Print)),
            icon: icon(c.icon()),
            ..MenuSlot::default()
        })
        .collect()
}

fn tool_items(
    actions: &[Option<Action>],
    state: &AppState,
    active: Option<Action>,
) -> Vec<ToolItem> {
    actions
        .iter()
        .map(|slot| {
            let Some(action) = *slot else {
                return ToolItem::default();
            };
            let entry = entry_of(action, runtime_ready(action, state), state);
            let tip = match (action, state.session.undo_step(), state.session.redo_step()) {
                (Action::Undo, Some(change), _) => format!("Undo {} (Ctrl+Z)", change.label()),
                (Action::Redo, _, Some(change)) => format!("Redo {} (Ctrl+Y)", change.label()),
                _ => action.hover_tip(),
            };
            ToolItem {
                action: Some(action),
                tip,
                enabled: entry.enabled,
                on: Some(action) == active,
                icon: entry.icon.and_then(icon),
                menu: matches!(action, Action::MeasureTool | Action::StraightenTool),
            }
        })
        .collect()
}

/// Whether a command can actually run right now, on top of its static availability
/// (ScanIt's own `update_buttons`).
fn runtime_ready(action: Action, st: &AppState) -> bool {
    let busy = st.job.is_some() || st.resetting;
    let session = &st.session;
    match action {
        Action::Prescan => st.capabilities.is_some() && !busy,
        Action::Abort => busy,
        Action::FindOriginals | Action::WholeBed | Action::FindScanners => !busy,
        Action::FitToWindow | Action::ActualSize => {
            session.current().is_some() || session.shown().is_some()
        }
        Action::Undo => session.undo_step().is_some() && !busy,
        Action::Redo => session.redo_step().is_some() && !busy,
        Action::ScanCropBox => {
            !busy
                && session
                    .current()
                    .is_some_and(|b| b.full || st.capabilities.is_some())
        }
        Action::CopyScan => session.shown().is_some() || session.current().is_some(),
        Action::DeleteSelected => !session.is_empty(),
        Action::Close => !session.is_empty() && !busy,
        Action::ShowPreview => session.current().is_some(),
        Action::SelectAllCards | Action::SelectNoneCards | Action::Save | Action::Print => {
            !session.listed().is_empty() && !busy
        }
        _ => true,
    }
}

/// Re-reads every menu, toolbar and prescan-bar property that depends on runtime state:
/// called after anything that can change them.
pub fn refresh_commands(window: &mut MainWindow, state: &SharedState) {
    let st = lock(state);
    window.menus = vec![
        bar_menu("File", &[menu::FILE_A, menu::FILE_B], &st),
        bar_menu("Edit", &[menu::EDIT_A, menu::EDIT_B], &st),
        bar_menu("Scan", &[menu::SCAN_A, menu::SCAN_B], &st),
        bar_menu("View", &[menu::VIEW_A], &st),
        bar_menu("Help", &[menu::HELP_A], &st),
    ];
    let active = Some(match st.tool {
        Tool::Select => Action::SelectTool,
        Tool::Hold => Action::HoldTool,
        Tool::Measure => Action::MeasureTool,
        Tool::Straighten => Action::StraightenTool,
    });
    window.tools = tool_items(toolbar::MAIN_TOOLBAR, &st, active);
    window.panel_tools = tool_items(toolbar::PANEL_TOP, &st, None);
    window.bottom_tools = tool_items(toolbar::PANEL_BOTTOM, &st, None);
    let busy = st.job.is_some();
    window.card_menu_items = card_menu_slots(menu::SCAN_CARD_MENU, busy);
    window.mother_menu_items = card_menu_slots(menu::MOTHER_CARD_MENU, busy);
    window.cards_adding = !busy;
    let add_lines: Vec<DpiSlot> = std::iter::once(DpiSlot {
        title: "Scan the crop box at:".into(),
        enabled: false,
        bold: false,
        checked: false,
    })
    .chain(
        st.capabilities
            .iter()
            .flat_map(|caps| caps.resolutions.iter())
            .map(|dpi| DpiSlot {
                title: format!("{dpi} dpi"),
                enabled: true,
                bold: false,
                checked: *dpi == st.scan_dpi,
            }),
    )
    .collect();
    window.add_dpi_items = add_lines;
    drop(st);
    update_prescan_bar(window, state);
    update_crop_info(window, state);
}

// ------------------------------------------------------------------ dispatch

/// Carries out a ready command; a command that is not ready yet is reported to the log and
/// otherwise ignored (the interface greys it out, so reaching here at all means a slip).
pub fn dispatch(window: &mut MainWindow, action: Action, state: &SharedState) {
    let ok = action.availability() == Availability::Ready && runtime_ready(action, &lock(state));
    if !ok {
        log_line(&format!(
            "yoksayildi (henuz hazir degil veya mesgul): {action:?}"
        ));
        return;
    }
    match action {
        Action::Exit => {
            if maybe_discard(window, state) {
                stop_and_remember(window, state);
                window.quit = true;
            }
            return;
        }
        Action::FindScanners => reset_and_refresh(window, state),
        Action::Prescan => start_or_abort(window, state),
        Action::Abort => {
            if let Some(job) = &lock(state).job {
                job.cancel();
            }
            // A stuck scanner never reaches the point where Abort is looked at: the warning
            // that resets it (and so ends the waiting read) is offered at once.
            if !demo_only() {
                lock(state).scanner_stuck = true;
                window.scanner_stuck = true;
            }
            say(window, "Stopping...");
        }
        Action::FindOriginals => find_originals(window, state),
        Action::WholeBed => {
            let bed = lock(state).bed();
            lock(state).crop = bed;
            window.crop_size_index = 0;
            set_crop_fields(window, state);
        }
        Action::FitToWindow => window.pane.fit(),
        Action::ActualSize => window.pane.set_percent(100.0),
        Action::ShowCoordinateRulers => {
            window.pane.show_rulers = !window.pane.show_rulers;
            window.pane.settle();
        }
        Action::SelectTool => set_tool(window, state, Tool::Select),
        Action::HoldTool => set_tool(window, state, Tool::Hold),
        Action::MeasureTool => set_tool(window, state, Tool::Measure),
        Action::StraightenTool => set_tool(window, state, Tool::Straighten),
        Action::ShowPreview => {
            lock(state).session.show_preview();
            refresh_session(window, state);
        }
        Action::Undo | Action::Redo => {
            let done = {
                let mut st = lock(state);
                if action == Action::Undo {
                    st.session.undo().map(|c| ("Undone", c))
                } else {
                    st.session.redo().map(|c| ("Redone", c))
                }
            };
            if let Some((verb, change)) = done {
                say(window, &format!("{verb}: {}", change.label()));
            }
            refresh_session(window, state);
        }
        Action::ScanCropBox => {
            let current = lock(state).session.current().map(|b| b.key);
            match current {
                Some(key) => add_from(window, state, key, None),
                None => say(window, "Press Scan or Prescan first, then choose the area."),
            }
        }
        Action::CopyScan => {
            let key = lock(state).session.selected_card();
            if let Some(key) = key {
                copy_key(window, state, key);
            }
        }
        Action::DeleteSelected => delete_selected(window, state),
        Action::Save => open_save_page(window, state, SaveTarget::Listed),
        Action::Settings => open_settings(window, state),
        Action::Print => open_print(window, state, None),
        Action::About => about(),
        Action::Close => close_session(window, state),
        Action::AddPictures => add_files(window, state, None),
        Action::OpenOutputFolder => open_folder(window, state),
        Action::RotateRight => orient(window, state, Turn::Right),
        Action::RotateLeft => orient(window, state, Turn::Left),
        Action::FlipHorizontal => orient(window, state, Turn::Flip),
        Action::FlipVertical => orient(window, state, Turn::FlipDown),
        Action::SelectAllCards => {
            lock(state).session.select_all();
            refresh_cards(window, state);
        }
        Action::SelectNoneCards => {
            lock(state).session.select_none();
            refresh_cards(window, state);
        }
    }
    refresh_commands(window, state);
}

fn set_tool(window: &mut MainWindow, state: &SharedState, tool: Tool) {
    let no_scan = {
        let mut st = lock(state);
        st.tool = tool;
        if tool != Tool::Straighten {
            st.gestures.line = None;
        }
        st.resize_line = false;
        st.session.shown().is_none()
    };
    let draggable = tool == Tool::Select && window.has_image && window.show_crop;
    window.crop_draggable = draggable;
    window.view_hold = tool == Tool::Hold;
    if no_scan {
        match tool {
            Tool::Measure => say(
                window,
                "Rulers go on scans: choose a scan on the right, then drag on it.",
            ),
            Tool::Straighten => say(
                window,
                "Straightening works on scans: choose a scan on the right, then drag on it.",
            ),
            Tool::Select | Tool::Hold => {}
        }
    }
    draw_overlay(window, state);
    refresh_commands(window, state);
}

// ------------------------------------------------------------------ devices

fn device_label(info: &DeviceInfo) -> String {
    if info.backend == BackendKind::Demo {
        info.name.clone()
    } else {
        format!("{} ({})", info.name, info.backend.label())
    }
}

/// Every device every backend currently sees, in the order a combo-box index lines up with.
fn all_devices(demo_only: bool) -> Vec<DeviceInfo> {
    backends(demo_only)
        .iter()
        .flat_map(|b| b.devices())
        .collect()
}

/// What opening a device gives back.
type OpenResult = Result<Box<dyn Scanner>, ScanError>;

/// Opens the `index`-th device of [`all_devices`], if there is one.
fn open_nth_device(demo_only: bool, index: usize) -> Option<(DeviceInfo, OpenResult)> {
    let mut remaining = index;
    for backend in backends(demo_only) {
        for info in backend.devices() {
            if remaining == 0 {
                let result = backend.open(&info);
                return Some((info, result));
            }
            remaining -= 1;
        }
    }
    None
}

fn refresh_devices(window: &mut MainWindow, state: &SharedState) {
    let found: Vec<DeviceInfo> = all_devices(demo_only());
    let labels: Vec<String> = if found.is_empty() {
        vec!["No scanner found".into()]
    } else {
        found.iter().map(device_label).collect()
    };
    window.device_items = labels;
    window.device_index = 0;
    window.device_trouble = found.is_empty();
    window.device_note = if found.is_empty() {
        "No scanner found. Check the cable and press the refresh button.".into()
    } else {
        "".into()
    };
    refresh_capabilities(window, state);
}

/// Refresh: first brings back scanners left stuck by a cut-off scan (off the UI thread: a
/// silent scanner takes seconds), then finds the scanners again.
pub fn reset_and_refresh(window: &mut MainWindow, state: &SharedState) {
    {
        let mut st = lock(state);
        // a running scan is no reason to wait: resetting ends a read the scanner never answers
        if st.resetting {
            return;
        }
        st.resetting = true;
    }
    refresh_commands(window, state);
    say(window, "Resetting the scanner...");
    let demo = demo_only();
    std::thread::spawn(move || {
        let recoveries: Vec<_> = backends(demo)
            .iter()
            .flat_map(|backend| backend.recover())
            .collect();
        later::post(move |window, state| {
            for recovery in &recoveries {
                log_line(&format!("scanner reset: {}", recovery.note));
            }
            let stuck = recoveries.iter().any(|r| !r.answers);
            {
                let mut st = lock(state);
                st.resetting = false;
                st.scanner_stuck = stuck;
            }
            window.scanner_stuck = stuck;
            // a scan that was running ends by itself now; leave its device as it is
            if lock(state).job.is_none() {
                refresh_devices(window, state);
            }
            if stuck {
                say(
                    window,
                    "The scanner does not answer. Switch it off and on, then press Refresh.",
                );
            }
            refresh_commands(window, state);
        });
    });
}

/// Opens the selected device just to read its capabilities (bed size, resolutions, modes),
/// then closes it again.
pub fn refresh_capabilities(window: &mut MainWindow, state: &SharedState) {
    let index = window.device_index;
    match open_nth_device(demo_only(), index) {
        Some((info, Ok(mut scanner))) => {
            let caps = scanner.capabilities().clone();
            scanner.close();
            let bed = caps.bed();
            let mut st = lock(state);
            st.mode = st.mode.snapped(&caps.resolutions);
            st.scan_dpi = caps.nearest_resolution(st.scan_dpi);
            st.crop = st.crop.clamped(bed.w, bed.h);
            st.device_info = Some(info.clone());
            st.capabilities = Some(caps.clone());
            drop(st);
            say(window, &format!("Ready: {}", info.name));
        }
        Some((info, Err(err))) => {
            log_line(&format!("scanner could not be opened: {err:?}"));
            let mut st = lock(state);
            st.device_info = Some(info);
            st.capabilities = None;
        }
        None => {
            let mut st = lock(state);
            st.device_info = None;
            st.capabilities = None;
        }
    }
    update_dpi_menu(window, state);
    update_bed(window, state);
    set_crop_fields(window, state);
    lock(state).view = None;
    show_view(window, state);
    refresh_commands(window, state);
}

// ------------------------------------------------------------------ crop and view

fn update_bed(window: &mut MainWindow, state: &SharedState) {
    let (w, h) = lock(state).shown().size();
    set_bed(window, w, h);
}

fn set_bed(window: &mut MainWindow, w: f64, h: f64) {
    window.pane.bed_w = w as f32;
    window.pane.bed_h = h as f32;
}

/// Writes `crop` (bed mm) in the Crop section's boxes and draws it where it is `shown`.
pub fn show_crop_box(window: &mut MainWindow, crop: Rect, shown: Rect) {
    window.crop_x = format!("{:.1}", crop.x);
    window.crop_y = format!("{:.1}", crop.y);
    window.crop_w = format!("{:.1}", crop.w);
    window.crop_h = format!("{:.1}", crop.h);
    window.crop_x_mm = shown.x as f32;
    window.crop_y_mm = shown.y as f32;
    window.crop_w_mm = shown.w as f32;
    window.crop_h_mm = shown.h as f32;
}

/// An arrow key on the crop box: moves it by a pixel of the preview (Shift: ten), or with Ctrl
/// its bottom right corner (ScanIt's own `PreviewPane.keyPressEvent`).
pub fn crop_key(
    window: &mut MainWindow,
    state: &SharedState,
    way: (i32, i32),
    shift: bool,
    ctrl: bool,
) {
    let moved = {
        let st = lock(state);
        let shown = st.shown();
        let dpi = st.session.current().map_or(300, |b| b.info.dpi.max(1));
        let step =
            scanplus_core::model::MM_PER_INCH / f64::from(dpi) * if shift { 10.0 } else { 1.0 };
        let grip = if ctrl { Grip::BottomRight } else { Grip::Move };
        shown.to_bed(cropbox::dragged(
            grip,
            shown.to_display(st.crop),
            f64::from(way.0) * step,
            f64::from(way.1) * step,
            shown.size(),
        ))
    };
    if moved.w < cropbox::MIN_MM || moved.h < cropbox::MIN_MM {
        return;
    }
    let changed = lock(state).crop != moved;
    lock(state).crop = moved;
    if changed {
        window.crop_size_index = 1;
    }
    set_crop_fields(window, state);
}

pub fn set_crop_fields(window: &mut MainWindow, state: &SharedState) {
    let (crop, shown) = {
        let st = lock(state);
        (st.crop, st.shown())
    };
    show_crop_box(window, crop, shown.to_display(crop));
    update_crop_info(window, state);
}

/// The Crop section's line and the status bar's size: how big the scan of the crop box will
/// be (ScanIt's own `update_crop_info`).
pub fn update_crop_info(window: &mut MainWindow, state: &SharedState) {
    let st = lock(state);
    let settings = scan_settings(window, &st);
    let (w, h, bytes) = estimated_size(&settings, st.bed());
    let mb = bytes as f64 / 1024.0 / 1024.0;
    window.crop_info = format!(
        "Scan size: {w} x {h} pixels at {} dpi ({mb:.1} MB uncompressed)",
        settings.scan_dpi
    );
    window.size_text = format!("{w} x {h} px, {mb:.1} MB");
}

/// The Prescan bar's text, tip and enabled state: the button doubles as Abort while a scan
/// runs.
fn update_prescan_bar(window: &mut MainWindow, state: &SharedState) {
    let st = lock(state);
    let busy = st.job.is_some();
    let ready = st.capabilities.is_some() && !busy;
    window.prescan_label = if busy {
        "Abort".into()
    } else {
        st.mode.button_label()
    };
    window.prescan_enabled = ready || busy;
    window.prescan_menu_enabled = !busy && st.capabilities.is_some();
    window.prescan_tip = if busy {
        "Stop the running prescan or scan; the part already scanned is kept.".to_owned()
    } else if st.mode.is_full() {
        format!(
            "Scan the whole bed at {} dpi; the + of its card then cuts the crop box out of it (F5)",
            st.mode.dpi()
        )
    } else {
        format!(
            "Prescan the whole bed at {} dpi; the + of its card then scans the crop box again (F5)",
            st.mode.dpi()
        )
    };
}

pub fn update_dpi_menu(window: &mut MainWindow, state: &SharedState) {
    let st = lock(state);
    let Some(caps) = &st.capabilities else {
        window.prescan_menu_items.clear();
        return;
    };
    let lines = scan::dpi_menu_lines(&caps.resolutions, st.mode);
    let items: Vec<DpiSlot> = lines
        .iter()
        .map(|line| match *line {
            DpiMenuLine::Header(full) => DpiSlot {
                title: (if full { "Full scan" } else { "Preview + scan" }).into(),
                enabled: false,
                bold: full,
                checked: false,
            },
            DpiMenuLine::Choice(mode, current) => DpiSlot {
                title: format!(
                    "{} {} dpi",
                    if mode.is_full() { "Scan" } else { "Prescan" },
                    mode.dpi()
                ),
                enabled: true,
                bold: mode.is_full(),
                checked: current,
            },
        })
        .collect();
    window.prescan_menu_items = items;
}

fn selected_color_mode(window: &MainWindow) -> ColorMode {
    match window.mode_index {
        1 => ColorMode::Gray,
        2 => ColorMode::BlackWhite,
        _ => ColorMode::Color,
    }
}

/// The corrections the settings column shows, and the turn of the preview (ScanIt's own
/// `adjustments`).
fn ui_adjust(window: &MainWindow, st: &AppState) -> Adjustments {
    Adjustments {
        mode: selected_color_mode(window),
        auto_levels: window.auto_levels,
        black_clip: f64::from(window.black_clip),
        white_clip: f64::from(window.white_clip),
        balance: match window.balance_index {
            1 => ColorBalance::Neutral,
            2 => ColorBalance::White,
            _ => ColorBalance::None,
        },
        brightness: window.brightness.clamp(-100, 100),
        contrast: window.contrast.clamp(-100, 100),
        gamma: f64::from(window.gamma).clamp(0.2, 5.0),
        descreen: window.descreen,
        sharpen: sharpen_of(window.sharpen_index),
        threshold: window.threshold.clamp(1, 254) as u8,
        rotation: st.rotation,
        mirror: st.mirror,
        invert: window.invert,
        angle: 0.0,
    }
}

/// The corrections the preview is drawn with: the settings column's, without the turn (the
/// crop box is drawn on the bed as it lies; `ASAMALAR.md` > Açık kalemler).
/// The preview's corrections: the scans' own, turned and mirrored like them (ScanIt's own
/// `refresh_display`).
fn preview_adjust(window: &MainWindow, st: &AppState) -> Adjustments {
    ui_adjust(window, st)
}

fn sharpen_of(index: usize) -> Sharpen {
    match index {
        1 => Sharpen::Light,
        2 => Sharpen::Strong,
        _ => Sharpen::None,
    }
}

fn sharpen_index(sharpen: Sharpen) -> usize {
    match sharpen {
        Sharpen::None => 0,
        Sharpen::Light => 1,
        Sharpen::Strong => 2,
    }
}

/// What a scan made now is made with (ScanIt's own `scan_settings`): a full scan's crop box is
/// cut out at its own resolution, a prescan's is scanned again at [`AppState::scan_dpi`].
fn scan_settings(window: &MainWindow, st: &AppState) -> ScanSettings {
    let preview_dpi = st.mode.dpi();
    ScanSettings {
        source: Source::Flatbed,
        mode: selected_color_mode(window),
        preview_dpi,
        scan_dpi: if st.mode.is_full() {
            preview_dpi
        } else {
            st.scan_dpi
        },
        crop: Some(st.crop),
        adjust: ui_adjust(window, st),
    }
}

/// Draws the middle view: the shown scan with its own corrections, or the group in the
/// preview with the crop box, or nothing yet (ScanIt's own `show_scan` / `refresh_display`).
fn show_view(window: &mut MainWindow, state: &SharedState) {
    let mut st = lock(state);
    let sig = if let Some(scan) = st.session.shown() {
        ViewSig::Scan(
            scan.key,
            scan.adjust(),
            Arc::as_ptr(&scan.small) as usize,
            scan.finished_size(),
        )
    } else if let Some(batch) = st.session.current() {
        ViewSig::Preview(batch.key, preview_adjust(window, &st))
    } else {
        ViewSig::Empty
    };
    if st.view.as_ref() == Some(&sig) {
        drop(st);
        draw_overlay(window, state);
        return;
    }
    let same_scan =
        matches!((&st.view, &sig), (Some(ViewSig::Scan(a, ..)), ViewSig::Scan(b, ..)) if a == b);
    if !same_scan {
        st.gestures.reset();
        st.resize_line = false;
    }
    st.view_base = None;
    window.ruler_tags = Vec::new();
    match &sig {
        ViewSig::Scan(..) => {
            let Some(scan) = st.session.shown() else {
                return;
            };
            let picture = scanplus_raster::apply(&scan.small, &scan.adjust());
            let (w_mm, h_mm) = scan.size_mm();
            let (fw, fh) = scan.finished_size();
            window.view_label = format!(
                "{}  ({fw} x {fh} px, {} dpi)",
                scan.name,
                dpi_text(scan.dpi)
            );
            let filter = (scan.settings.adjust.descreen, scan.settings.adjust.sharpen);
            show_picture(window, &picture);
            window.pane.picture_full_w = fw as f32;
            st.view_base = Some(Arc::new(picture));
            set_bed(window, w_mm, h_mm);
            window.show_crop = false;
            // the Filter boxes show the scan's own filter (ScanIt's own `show_filter_of`)
            window.descreen = filter.0;
            window.sharpen_index = sharpen_index(filter.1);
            st.filter_shown = filter;
        }
        ViewSig::Preview(_, adjust) => {
            let Some(batch) = st.session.current() else {
                return;
            };
            let picture = scanplus_raster::apply(&batch.small, adjust);
            let k = scanplus_core::model::MM_PER_INCH / f64::from(batch.info.dpi.max(1));
            let turned = st.shown().turns % 2 == 1;
            let (w, h) = (batch.image.width, batch.image.height);
            let (w, h) = if turned { (h, w) } else { (w, h) };
            window.view_label = batch.tip();
            show_picture(window, &picture);
            window.pane.picture_full_w = w as f32;
            set_bed(window, f64::from(w) * k, f64::from(h) * k);
            window.show_crop = true;
        }
        ViewSig::Empty => {
            window.has_image = false;
            window.view_label = "".into();
            window.show_crop = true;
            let (w, h) = st.shown().size();
            set_bed(window, w, h);
        }
    }
    let draggable = st.tool == Tool::Select && window.has_image && window.show_crop;
    window.crop_draggable = draggable;
    st.view = Some(sig);
    drop(st);
    draw_overlay(window, state);
}

// ------------------------------------------------------------------ rulers and straightening

/// The shown scan with its rulers (as they are being dragged), the chosen one's end points
/// and a line being drawn laid over it; the chosen ruler's length in the status bar.
fn draw_overlay(window: &mut MainWindow, state: &SharedState) {
    let mut st = lock(state);
    st.angle_shown = false;
    let (Some(scan), Some(base)) = (st.session.shown(), st.view_base.clone()) else {
        return;
    };
    let k = scan.shown_scale(&base);
    let own = st.gestures.rulers(&scan.rulers);
    let rulers: Vec<Ruler> = own.iter().map(|r| r.scaled(k)).collect();
    let mut marks = Vec::new();
    if let Some(r) = st.gestures.chosen.and_then(|i| rulers.get(i)) {
        marks.push(Mark::Chosen(*r));
    }
    if let Some(line) = st.gestures.line {
        marks.push(Mark::Line(line.scaled(k)));
    }
    let picture = scanplus_raster::burn_rulers(&base, &rulers, scan.dpi * k);
    let scale = f64::from(window.pane.scale());
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        st.view_scale
    };
    let picture = scanplus_raster::draw_marks(&picture, &marks, scale);
    let line = st.gestures.line;
    let dpi = scan.dpi;
    let (bw, bh) = (f64::from(base.width.max(1)), f64::from(base.height.max(1)));
    let tags: Vec<RulerTag> = rulers
        .iter()
        .zip(own.iter())
        .enumerate()
        .map(|(i, (shown, r))| {
            let chosen = st.gestures.chosen == Some(i);
            RulerTag {
                x1: (shown.x1 / bw) as f32,
                y1: (shown.y1 / bh) as f32,
                x2: (shown.x2 / bw) as f32,
                y2: (shown.y2 / bh) as f32,
                text: if chosen {
                    format!("{:.1} mm  \u{b7}  {}", r.length_mm(dpi), r.label())
                } else {
                    r.label()
                },
                chosen,
            }
        })
        .collect();
    drop(st);
    show_picture(window, &picture);
    window.ruler_tags = tags;
    if let Some(line) = line {
        window.status_text = format!(
            "{:.1} mm, pointing at {:.1}\u{b0}",
            line.length_mm(dpi),
            line.angle()
        );
    }
}

/// The calibration of File > Settings: plain at 100 %, otherwise it overrides (ScanIt's own
/// `default_ruler`).
fn default_ruler(percent: f64) -> Ruler {
    let scale = percent / 100.0;
    let kind = if (scale - 1.0).abs() < f64::EPSILON {
        RulerKind::Plain
    } else {
        RulerKind::Override
    };
    Ruler::new(0.0, 0.0, 0.0, 0.0).calibrated(scale, kind)
}

/// The ruler the calibration menu is about: the chosen one, else the one new rulers copy.
fn target_ruler(st: &AppState) -> Ruler {
    st.session
        .shown()
        .and_then(|scan| st.gestures.chosen.and_then(|i| scan.rulers.get(i)))
        .copied()
        .unwrap_or(st.new_ruler)
}

/// A point of the view, given in fractions of the picture, in finished-scan pixels; and how
/// many finished-scan pixels a screen pixel is.
fn view_point(st: &AppState, fx: f32, fy: f32) -> Option<((f64, f64), f64)> {
    let scan = st.session.shown()?;
    let (w, h) = scan.finished_size();
    let k = st.view_base.as_ref().map_or(1.0, |b| scan.shown_scale(b));
    let per_screen = 1.0 / (st.view_scale * k).max(1e-6);
    Some((
        (f64::from(fx) * f64::from(w), f64::from(fy) * f64::from(h)),
        per_screen,
    ))
}

pub fn view_press(window: &mut MainWindow, state: &SharedState, fx: f32, fy: f32, shift: bool) {
    {
        let mut st = lock(state);
        let scale = window.pane.scale();
        if scale.is_finite() && scale > 0.0 {
            st.view_scale = f64::from(scale);
        }
        st.shift = shift;
        let Some((p, per_screen)) = view_point(&st, fx, fy) else {
            return;
        };
        let Some((rulers, dpi)) = st.session.shown().map(|s| (s.rulers.clone(), s.dpi)) else {
            return;
        };
        let mode = if st.resize_line || st.tool == Tool::Straighten {
            PressMode::Line
        } else if st.tool == Tool::Measure {
            PressMode::Measure(st.new_ruler)
        } else {
            PressMode::Select
        };
        st.gestures.press(mode, p, &rulers, dpi, GRAB * per_screen);
    }
    draw_overlay(window, state);
}

pub fn view_move(window: &mut MainWindow, state: &SharedState, fx: f32, fy: f32, shift: bool) {
    {
        let mut st = lock(state);
        if !st.gestures.dragging() {
            return;
        }
        let Some((p, _)) = view_point(&st, fx, fy) else {
            return;
        };
        st.shift = shift;
        let level = shift;
        st.gestures.moved(p, level);
    }
    draw_overlay(window, state);
}

pub fn view_release(
    window: &mut MainWindow,
    state: &SharedState,
    fx: f32,
    fy: f32,
    at: (f32, f32),
) {
    let (outcome, key, resize) = {
        let mut st = lock(state);
        let Some((p, per_screen)) = view_point(&st, fx, fy) else {
            return;
        };
        let Some((key, dpi)) = st.session.shown().map(|s| (s.key, s.dpi)) else {
            return;
        };
        let level = st.shift;
        st.gestures.moved(p, level);
        (
            st.gestures.release(dpi, GRAB * per_screen),
            key,
            st.resize_line,
        )
    };
    match outcome {
        Outcome::Nothing => draw_overlay(window, state),
        Outcome::Rulers { rulers, added } => keep_rulers(window, state, key, rulers, added),
        Outcome::Line(line) if resize => {
            let Some(dpi) = lock(state).session.shown().map(|s| s.dpi) else {
                return;
            };
            let now_mm = line.length_px() * scanplus_core::model::MM_PER_INCH / dpi.max(1.0);
            ask_number(
                window,
                state,
                NumberAsk::Distance { key, now_mm },
                "Resize Picture to Ruler",
                "Real distance between the two points (mm). The picture is scaled to match:",
                &format!("{now_mm:.1}"),
            );
        }
        Outcome::Line(line) => angle_menu(window, state, line, at),
    }
}

/// The rulers of a scan were laid, moved or removed: they are kept with it (Undo takes them
/// back); a new one sends the tool back to Select (one ruler per drag, as ScanIt does).
fn keep_rulers(
    window: &mut MainWindow,
    state: &SharedState,
    key: ScanKey,
    rulers: Vec<Ruler>,
    added: bool,
) {
    let (n, name) = {
        let mut st = lock(state);
        let n = rulers.len();
        st.session
            .edit_scan(key, Change::Ruler, |scan| scan.rulers = rulers);
        let name = st
            .session
            .scan(key)
            .map(|s| s.name.clone())
            .unwrap_or_default();
        (n, name)
    };
    if added {
        set_tool(window, state, Tool::Select);
    }
    refresh_session(window, state);
    say(
        window,
        &format!("{n} ruler(s) on {name}; they are saved with it."),
    );
}

pub fn view_key(window: &mut MainWindow, state: &SharedState, delete: bool) {
    let outcome = {
        let mut st = lock(state);
        if delete {
            let rulers = st
                .session
                .shown()
                .map(|s| s.rulers.clone())
                .unwrap_or_default();
            st.gestures.delete(&rulers)
        } else {
            st.gestures.chosen = None;
            st.gestures.line = None;
            Outcome::Nothing
        }
    };
    let key = lock(state).session.shown().map(|s| s.key);
    match (outcome, key) {
        (Outcome::Rulers { rulers, .. }, Some(key)) => {
            keep_rulers(window, state, key, rulers, false)
        }
        _ => draw_overlay(window, state),
    }
}

/// Opens a menu Rust filled at `(x, y)` of the window.
fn open_menu(
    window: &mut MainWindow,
    state: &SharedState,
    lines: Vec<(String, bool, MenuCommand)>,
    at: (f32, f32),
) {
    let slots: Vec<MenuSlot> = lines
        .iter()
        .map(|(title, enabled, command)| MenuSlot {
            title: title.as_str().into(),
            enabled: *enabled && *command != MenuCommand::Title,
            ..MenuSlot::default()
        })
        .collect();
    lock(state).rust_menu = lines.into_iter().map(|(_, _, c)| c).collect();
    window.rust_menu_items = slots;
    window.popup_line = None;
    window.popup_at = at;
    window.popup = Some(Popup::Tool);
}

/// The arrow beside Measure (the calibration) or Straighten (undo it, turn by).
pub fn tool_menu(window: &mut MainWindow, state: &SharedState, action: Action, at: (f32, f32)) {
    let lines = {
        let st = lock(state);
        match action {
            Action::MeasureTool => {
                let r = target_ruler(&st);
                let mine = default_ruler(st.ruler_percent);
                let tick = |on: bool| if on { "\u{2713} " } else { "    " };
                vec![
                    (
                        format!(
                            "{}{}",
                            tick(r.kind != RulerKind::Percent),
                            if mine.kind == RulerKind::Override {
                                "Ruler (override)"
                            } else {
                                "Ruler"
                            }
                        ),
                        true,
                        MenuCommand::CalibrateRuler,
                    ),
                    (
                        format!(
                            "{}Percentage... ({:.2} %)",
                            tick(r.kind == RulerKind::Percent),
                            r.scale * 100.0
                        ),
                        true,
                        MenuCommand::CalibratePercent,
                    ),
                    (
                        "    Resize Picture to Ruler...".to_owned(),
                        st.session.shown().is_some(),
                        MenuCommand::ResizeToRuler,
                    ),
                ]
            }
            Action::StraightenTool => {
                let angle = st.session.shown().map_or(0.0, |s| s.settings.adjust.angle);
                vec![
                    (
                        if angle == 0.0 {
                            "Undo Straightening".to_owned()
                        } else {
                            format!("Undo Straightening ({angle:+.2}\u{b0})")
                        },
                        angle != 0.0,
                        MenuCommand::UndoStraighten,
                    ),
                    (
                        "Turn by...".to_owned(),
                        st.session.shown().is_some(),
                        MenuCommand::TurnBy,
                    ),
                ]
            }
            _ => return,
        }
    };
    open_menu(window, state, lines, at);
}

/// The mouse is on line `index` of the menu Rust opened (-1: on none). On an angle of the
/// angle menu the scan is shown turned to it; elsewhere as it is (ScanIt's own `on_angle_line`).
pub fn rust_menu_hovered(window: &mut MainWindow, state: &SharedState, index: Option<usize>) {
    let angle = {
        let st = lock(state);
        let command = index.and_then(|i| st.rust_menu.get(i)).copied();
        let now = st.session.shown().map(|s| s.settings.adjust.angle);
        match (command, now, st.gestures.line) {
            (Some(MenuCommand::PointAt(target)), Some(now), Some(line)) => {
                Some(normal_angle(now + turn_to(line.angle(), target)))
            }
            _ => None,
        }
    };
    match angle {
        Some(angle) => show_angled(window, state, angle),
        None => unshow_angled(window, state),
    }
}

/// Shows the shown scan turned by `angle` in all, with its rulers and the drawn line, without
/// keeping it (ScanIt's own `_show_angled`).
fn show_angled(window: &mut MainWindow, state: &SharedState, angle: f64) {
    let picture = {
        let mut st = lock(state);
        let Some(scan) = st.session.shown() else {
            return;
        };
        let (w, h) = scan.straight_size();
        let map = reangled(w, h, scan.settings.adjust.angle, angle);
        let base = scanplus_raster::apply(
            &scan.small,
            &Adjustments {
                angle,
                ..scan.adjust()
            },
        );
        let (fw, fh) = angled_size(w, h, angle);
        let k = f64::from(base.width.max(base.height)) / f64::from(fw.max(fh).max(1));
        let rulers: Vec<Ruler> = scan
            .rulers
            .iter()
            .map(|r| r.mapped(&map).scaled(k))
            .collect();
        let marks: Vec<Mark> = st
            .gestures
            .line
            .map(|line| Mark::Line(line.mapped(&map).scaled(k)))
            .into_iter()
            .collect();
        let picture = scanplus_raster::burn_rulers(&base, &rulers, scan.dpi * k);
        let picture = scanplus_raster::draw_marks(&picture, &marks, st.view_scale);
        st.angle_shown = true;
        picture
    };
    show_picture(window, &picture);
    // the labels would sit where the rulers were before the turn
    window.ruler_tags = Vec::new();
}

/// The scan as it is again, after [`show_angled`].
fn unshow_angled(window: &mut MainWindow, state: &SharedState) {
    if lock(state).angle_shown {
        draw_overlay(window, state);
    }
}

/// A line was drawn on the shown scan: a menu of angles for it (ScanIt's own `on_angle_line`;
/// pointing at an angle shows the turned picture, [`rust_menu_hovered`]).
fn angle_menu(window: &mut MainWindow, state: &SharedState, line: Ruler, at: (f32, f32)) {
    let mut lines = vec![(
        format!("The line points at {:.1}\u{b0}", line.angle()),
        false,
        MenuCommand::Title,
    )];
    for target in [0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
        lines.push((
            format!("{target}\u{b0}"),
            true,
            MenuCommand::PointAt(target),
        ));
    }
    lines.push(("Custom angle...".to_owned(), true, MenuCommand::CustomAngle));
    open_menu(window, state, lines, at);
}

/// A line of the menu Rust opened was chosen.
pub fn rust_menu_picked(window: &mut MainWindow, state: &SharedState, index: usize) {
    unshow_angled(window, state);
    let command = lock(state).rust_menu.get(index).copied();
    let Some(command) = command else {
        return;
    };
    let shown = lock(state)
        .session
        .shown()
        .map(|s| (s.key, s.settings.adjust.angle));
    let line = lock(state).gestures.line;
    match command {
        MenuCommand::Title => {}
        MenuCommand::CalibrateRuler => {
            let model = default_ruler(lock(state).ruler_percent);
            calibrate(window, state, model);
        }
        MenuCommand::CalibratePercent => {
            let now = target_ruler(&lock(state)).scale * 100.0;
            ask_number(
                window,
                state,
                NumberAsk::Percentage,
                "Ruler",
                "Percentage (the original is shown at, %):",
                &format!("{now:.2}"),
            );
        }
        MenuCommand::ResizeToRuler => {
            if shown.is_none() {
                say(
                    window,
                    "This works on scans: choose one on the right first.",
                );
                return;
            }
            {
                let mut st = lock(state);
                st.resize_line = true;
                st.gestures.line = None;
            }
            say(
                window,
                "Resize Picture to Ruler: drag from one point to another of known distance.",
            );
        }
        MenuCommand::UndoStraighten => {
            if let Some((key, _)) = shown {
                turn_scan(window, state, key, 0.0);
            }
        }
        MenuCommand::TurnBy => {
            if let Some((key, angle)) = shown {
                ask_number(
                    window,
                    state,
                    NumberAsk::TurnBy { key },
                    "Straighten",
                    "Turn the picture clockwise by (degrees):",
                    &format!("{angle:.2}"),
                );
            }
        }
        MenuCommand::PointAt(target) => {
            if let (Some((key, now)), Some(line)) = (shown, line) {
                lock(state).gestures.line = None;
                set_tool(window, state, Tool::Select);
                turn_scan(
                    window,
                    state,
                    key,
                    normal_angle(now + turn_to(line.angle(), target)),
                );
            }
        }
        MenuCommand::CustomAngle => {
            if let (Some((key, _)), Some(line)) = (shown, line) {
                ask_number(
                    window,
                    state,
                    NumberAsk::PointAt {
                        key,
                        line_angle: line.angle(),
                    },
                    "Straighten",
                    "The line should point at (degrees; 0 = right, 90 = up):",
                    &format!("{:.1}", line.angle()),
                );
            }
        }
    }
}

/// Gives the chosen ruler (only that one) the calibration of `model`; with none chosen, the
/// rulers drawn from now on get it (ScanIt's own `_calibrate`).
fn calibrate(window: &mut MainWindow, state: &SharedState, model: Ruler) {
    let chosen = {
        let st = lock(state);
        st.session.shown().and_then(|scan| {
            st.gestures
                .chosen
                .filter(|i| *i < scan.rulers.len())
                .map(|i| (scan.key, i, scan.rulers.clone()))
        })
    };
    match chosen {
        Some((key, index, mut rulers)) => {
            if let Some(r) = rulers.get_mut(index) {
                *r = r.calibrated(model.scale, model.kind);
            }
            say(window, &format!("Chosen ruler: {}.", model.label()));
            keep_rulers(window, state, key, rulers, false);
        }
        None => {
            lock(state).new_ruler = model;
            say(window, &format!("New rulers: {}.", model.label()));
        }
    }
}

/// Turns a scan by `angle` degrees clockwise in all (ScanIt's own `set_scan_angle`).
fn turn_scan(window: &mut MainWindow, state: &SharedState, key: ScanKey, angle: f64) {
    let (changed, name, now) = {
        let mut st = lock(state);
        let changed = st.session.set_angle(key, angle);
        let (name, now) = st
            .session
            .scan(key)
            .map(|s| (s.name.clone(), s.settings.adjust.angle))
            .unwrap_or_default();
        (changed, name, now)
    };
    if changed {
        say(
            window,
            &if now == 0.0 {
                format!("{name} is straight again.")
            } else {
                format!("{name} turned by {now:+.2}\u{b0}.")
            },
        );
    }
    refresh_session(window, state);
}

/// Asks for one number in the window's own question layer.
fn ask_number(
    window: &mut MainWindow,
    state: &SharedState,
    ask: NumberAsk,
    title: &str,
    label: &str,
    value: &str,
) {
    lock(state).number = Some(ask);
    window.number_title = title.into();
    window.number_label = label.into();
    window.number_text = value.into();
    window.number_visible = true;
    window.focus_number = true;
}

/// The number question was answered (`ok`) or cancelled.
pub fn number_done(window: &mut MainWindow, state: &SharedState, ok: bool) {
    let Some(ask) = lock(state).number else {
        window.number_visible = false;
        return;
    };
    let value = window
        .number_text
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite());
    if ok && value.is_none() {
        say(window, "Type a number, e.g. 12.5");
        return;
    }
    lock(state).number = None;
    window.number_visible = false;
    let value = value.filter(|_| ok);
    match ask {
        NumberAsk::Percentage => {
            if let Some(v) = value.filter(|v| (1.0..=10_000.0).contains(v)) {
                calibrate(
                    window,
                    state,
                    Ruler::new(0.0, 0.0, 0.0, 0.0).calibrated(v / 100.0, RulerKind::Percent),
                );
            }
        }
        NumberAsk::Distance { key, now_mm } => {
            {
                let mut st = lock(state);
                st.resize_line = false;
                st.gestures.line = None;
            }
            if let Some(v) = value.filter(|v| *v > 0.0 && now_mm > 0.0) {
                let k = v / now_mm;
                let done = lock(state).session.scale_scan(key, k);
                let text = {
                    let st = lock(state);
                    st.session.scan(key).map(|s| {
                        let (w, h) = s.size_mm();
                        format!(
                            "{}: scaled to {:.2} %, {w:.1} x {h:.1} mm.",
                            s.name,
                            k * 100.0
                        )
                    })
                };
                match (done, text) {
                    (true, Some(text)) => say(window, &text),
                    _ => say(window, "That size cannot be made."),
                }
            }
            refresh_session(window, state);
        }
        NumberAsk::TurnBy { key } => {
            if let Some(v) = value.filter(|v| (-180.0..=180.0).contains(v)) {
                turn_scan(window, state, key, v);
            }
        }
        NumberAsk::PointAt { key, line_angle } => {
            lock(state).gestures.line = None;
            set_tool(window, state, Tool::Select);
            if let Some(v) = value.filter(|v| (-360.0..=360.0).contains(v)) {
                let now = lock(state)
                    .session
                    .scan(key)
                    .map_or(0.0, |s| s.settings.adjust.angle);
                turn_scan(
                    window,
                    state,
                    key,
                    normal_angle(now + turn_to(line_angle, v)),
                );
            } else {
                draw_overlay(window, state);
            }
        }
    }
}

fn show_picture(window: &mut MainWindow, picture: &Picture) {
    let (w, h) = render::thumbnail_size(picture.width, picture.height);
    window.view_image = Some(render::thumbnail(picture));
    window.has_image = true;
    window.pane.picture_w = w as f32;
    window.pane.picture_h = h as f32;
    window.pane.settle();
}

// ------------------------------------------------------------------ cards

/// A card picture as a picture of the window, made once per picture.
fn card_image(picture: &Arc<Picture>, seen: &mut Vec<usize>) -> Handle {
    let address = Arc::as_ptr(picture) as usize;
    seen.push(address);
    CARD_IMAGES.with(|cache| {
        cache
            .borrow_mut()
            .entry(address)
            .or_insert_with(|| render::thumbnail(picture))
            .clone()
    })
}

/// Draws the session panel: the group drop-down and the cards (ScanIt's own
/// `SessionPanel._relayout`).
pub fn refresh_cards(window: &mut MainWindow, state: &SharedState) {
    let st = lock(state);
    let session = &st.session;
    let mut seen = Vec::new();
    let rows = session.rows();
    // the + in the middle of the crop box is the current group's own (ScanIt's `add_icon`)
    let current = session.current().map(|b| (CardKey::Batch(b.key), b.full));
    let mother = current.and_then(|(key, full)| {
        rows.iter()
            .position(|row| matches!(row, Row::Card(card) if card.key == key))
            .map(|line| (line, full))
    });
    window.crop_add_card = mother.map(|(line, _)| line);
    if let Some((_, full)) = mother {
        window.crop_add_icon = icon(if full { "add" } else { "image_add" });
    }
    let items: Vec<CardItem> = rows
        .into_iter()
        .map(|row| match row {
            Row::Separator => CardItem {
                separator: true,
                ..Default::default()
            },
            Row::Card(card) => {
                let thumb = match card.key {
                    CardKey::Batch(b) => session.batch(b).map(|x| Arc::clone(&x.thumb)),
                    CardKey::Scan(s) => session.scan(s).map(|x| Arc::clone(&x.thumb)),
                };
                CardItem {
                    separator: false,
                    mother: matches!(card.key, CardKey::Batch(_)),
                    name: card.name,
                    tip: card.tip,
                    ticked: card.ticked,
                    selected: card.selected,
                    unsaved: card.unsaved,
                    full: card.full,
                    picture: thumb.map(|t| card_image(&t, &mut seen)),
                }
            }
        })
        .collect();
    CARD_IMAGES.with(|cache| cache.borrow_mut().retain(|k, _| seen.contains(k)));
    window.cards = items;
    let groups: Vec<String> = session.filter_items().into_iter().collect();
    window.group_items = groups;
    window.group_index = session.filter_index();
    window.group_enabled = !session.batches().is_empty();
    let saving = st.save_target.is_some();
    drop(st);
    if saving {
        update_save_page(window, state);
    }
}

/// Everything that shows the session: the cards, the middle view and the commands.
pub fn refresh_session(window: &mut MainWindow, state: &SharedState) {
    refresh_cards(window, state);
    show_view(window, state);
    refresh_commands(window, state);
}

/// The card on line `index` of the list, if that line is a card.
pub fn card_at(state: &SharedState, index: usize) -> Option<CardKey> {
    let rows = lock(state).session.rows();
    match rows.get(index)? {
        Row::Card(card) => Some(card.key),
        Row::Separator => None,
    }
}

/// A card's picture as it is saved (a scan finished with its corrections, or a whole bed with
/// the preview's), and what to call it (ScanIt's own `picture_of`).
fn picture_of(
    window: &MainWindow,
    state: &SharedState,
    key: CardKey,
) -> Option<(Picture, String, f64)> {
    let st = lock(state);
    match key {
        CardKey::Batch(b) => {
            let batch = st.session.batch(b)?;
            let adjust = preview_adjust(window, &st);
            Some((
                saving::batch_picture(batch, &adjust),
                format!("Group {}", b.0),
                f64::from(batch.info.dpi),
            ))
        }
        CardKey::Scan(s) => {
            let scan = st.session.scan(s)?;
            Some((saving::finished(scan), scan.name.clone(), scan.dpi))
        }
    }
}

fn copy_key(window: &mut MainWindow, state: &SharedState, key: CardKey) {
    let Some((picture, what, _)) = picture_of(window, state, key) else {
        return;
    };
    match sysclip::put_picture(&picture) {
        Ok(()) => say(window, &format!("{what} copied to the clipboard.")),
        Err(message) => say(window, &message),
    }
}

/// Writes the picture to a file of its own and hands it to Paint; the scan itself stays here,
/// so what Paint saves does not change this session (ScanIt's own `open_with_paint`).
fn paint_key(window: &mut MainWindow, state: &SharedState, key: CardKey) {
    let Some((picture, what, dpi)) = picture_of(window, state, key) else {
        return;
    };
    let folder = std::env::temp_dir().join(FOLDER);
    let path = free_path(&folder, &what.replace(':', "-"), ".png", &[]);
    let written = std::fs::create_dir_all(&folder).and_then(|()| {
        scanplus_io::save_picture(
            &picture,
            &path,
            FileType::Png,
            dpi,
            90,
            TiffCompression::Lzw,
        )
    });
    if let Err(e) = written {
        say(
            window,
            &format!("Could not write the picture for Paint: {e}"),
        );
        return;
    }
    match std::process::Command::new("mspaint.exe").arg(&path).spawn() {
        Ok(_) => say(
            window,
            &format!("{what} opened with Paint ({}).", path.display()),
        ),
        Err(e) => {
            say(window, &format!("Paint could not be started: {e}"));
            ask(&format!("Paint could not be started:\n{e}"), Ask::Ok);
        }
    }
}

pub fn card_command(
    window: &mut MainWindow,
    state: &SharedState,
    key: CardKey,
    command: CardCommand,
) {
    match command {
        CardCommand::Copy => copy_key(window, state, key),
        CardCommand::Paint => paint_key(window, state, key),
        CardCommand::Open => {
            if let CardKey::Batch(b) = key {
                add_files(window, state, Some(b));
            }
        }
        CardCommand::Save => open_save_page(window, state, SaveTarget::One(key)),
        CardCommand::Print => open_print(window, state, Some(key)),
    }
}

/// The cross of a card: a scan goes right away (Undo brings it back); a group, with all of its
/// scans, after asking (ScanIt's own `remove_scan`).
pub fn remove_card(window: &mut MainWindow, state: &SharedState, key: CardKey) {
    match key {
        CardKey::Scan(s) => lock(state).session.remove_scan(s),
        CardKey::Batch(b) => {
            let n = lock(state).session.children(b);
            if ask(
                &format!("Remove group {} and its {n} scan(s)?", b.0),
                Ask::YesNo,
            ) != Answer::Yes
            {
                return;
            }
            lock(state).session.remove_batch(b);
            say(
                window,
                &format!(
                    "Group {} removed with {n} scan(s) (Ctrl+Z brings it back).",
                    b.0
                ),
            );
        }
    }
    refresh_session(window, state);
}

/// Edit > Delete Selected Scans: the ticked cards; a ticked mother goes with its scans.
fn delete_selected(window: &mut MainWindow, state: &SharedState) {
    let Some((n, unsaved)) = lock(state).session.delete_plan() else {
        say(window, "Tick the cards to delete first.");
        return;
    };
    if unsaved > 0
        && ask(
            &format!("Delete {n} scan(s)? {unsaved} of them are not saved."),
            Ask::YesNo,
        ) != Answer::Yes
    {
        return;
    }
    lock(state).session.delete_selected();
    refresh_session(window, state);
}

/// Turns or flips the ticked scans (or the one shown); with the preview shown, how the next
/// scans come out (ScanIt's own `_orient`).
fn orient(window: &mut MainWindow, state: &SharedState, turn: Turn) {
    let done = lock(state).session.orient(turn);
    match done {
        Oriented::Scans(_) => {}
        Oriented::Preview => {
            let text = {
                let mut st = lock(state);
                let (rotation, mirror) = oriented(turn, st.rotation, st.mirror);
                st.rotation = rotation;
                st.mirror = mirror;
                orientation_text(rotation, mirror)
            };
            say(window, &format!("New scans: {text}"));
            window.pane.fit();
            refresh_session(window, state);
            set_crop_fields(window, state);
            return;
        }
    }
    refresh_session(window, state);
}

fn orientation_text(rotation: Rotation, mirror: bool) -> String {
    let degrees = CLOCKWISE.iter().position(|r| *r == rotation).unwrap_or(0) * 90;
    if degrees == 0 && !mirror {
        "as scanned".to_owned()
    } else {
        format!("{degrees} degrees{}", if mirror { ", flipped" } else { "" })
    }
}

/// File > Add Pictures (or a mother's Open...): picture files join the list, e.g. to put them
/// into one PDF with the scans (ScanIt's own `add_files`).
fn add_files(window: &mut MainWindow, state: &SharedState, batch: Option<BatchKey>) {
    let folder = lock(state).folder.clone();
    let picked = rfd::FileDialog::new()
        .set_title("Add Pictures")
        .add_filter("Pictures", &["jpg", "jpeg", "png", "tif", "tiff", "bmp"])
        .set_directory(&folder)
        .set_parent(&Owner)
        .pick_files()
        .unwrap_or_default();
    for path in picked {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "picture".to_owned());
        let picture = match scanplus_io::read_picture(&path) {
            Ok(p) => p,
            Err(e) => {
                ask(
                    &format!(
                        "Could not open {}:\n{e}",
                        path.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    ),
                    Ask::Ok,
                );
                continue;
            }
        };
        let mode = if picture.space == scanplus_raster::ColorSpace::Rgb {
            ColorMode::Color
        } else {
            ColorMode::Gray
        };
        // the file's own resolution, rounded as Python does; 300 when it says none (ScanIt's own)
        let dpi = scanplus_io::read_dpi(&path)
            .map(f64::round_ties_even)
            .filter(|d| (1.0..=100_000.0).contains(d))
            .map_or(300, |d| d as u32);
        let settings = ScanSettings {
            mode,
            scan_dpi: dpi,
            ..ScanSettings::default()
        };
        lock(state)
            .session
            .add_scan(picture, f64::from(dpi), &name, "", settings, batch, true);
    }
    refresh_session(window, state);
}

fn open_folder(window: &mut MainWindow, state: &SharedState) {
    let folder = lock(state).folder.clone();
    if let Err(e) = std::fs::create_dir_all(&folder) {
        say(window, &format!("Could not make {}: {e}", folder.display()));
        return;
    }
    if let Err(e) = std::process::Command::new("explorer.exe")
        .arg(&folder)
        .spawn()
    {
        say(window, &format!("Could not open the folder: {e}"));
    }
}

/// Writes the given cards as `choice` into the output folder; marks the scans saved. Returns
/// whether anything was written (ScanIt's own `save`).
fn save_cards(
    window: &mut MainWindow,
    state: &SharedState,
    keys: &[CardKey],
    choice: SaveChoice,
    options: &SaveOptions,
    path: Option<&std::path::Path>,
) -> bool {
    let items = {
        let st = lock(state);
        let adjust = preview_adjust(window, &st);
        saving::outputs(&st.session, keys, &adjust)
    };
    if items.is_empty() {
        return false;
    }
    match saving::save(&items, choice, options, path) {
        Ok(written) => {
            let scans: Vec<ScanKey> = items.iter().filter_map(|o| o.scan).collect();
            lock(state).session.mark_saved(&scans);
            let names: Vec<String> = written
                .iter()
                .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect();
            say(window, &format!("Saved {}", names.join(", ")));
            refresh_session(window, state);
            !written.is_empty()
        }
        Err(e) => {
            ask(&format!("Could not save the file:\n{e}"), Ask::Ok);
            false
        }
    }
}

// ------------------------------------------------------------------ the Save page

/// The cards a Save page for `target` saves, in order.
fn save_keys(session: &Session, target: SaveTarget) -> Vec<CardKey> {
    match target {
        SaveTarget::Listed => session.selected_keys(),
        SaveTarget::One(key) => vec![key],
    }
}

/// Shows the Save page in the middle, for the ticked cards (or all listed) or one card
/// (ScanIt's own `save_dialog` / `save_one`); the list then only takes ticks.
fn open_save_page(window: &mut MainWindow, state: &SharedState, target: SaveTarget) {
    let form = {
        let mut st = lock(state);
        if save_keys(&st.session, target).is_empty() {
            return;
        }
        st.save_target = Some(target);
        let options = st.save_options();
        let choice = st
            .store
            .text(Setting::SaveChoice)
            .and_then(|t| SaveChoice::parse(&t))
            .unwrap_or(SaveChoice::PdfOne);
        SaveForm::start(
            choice,
            &options.folder,
            options.jpeg_quality,
            options.tiff_compression,
        )
    };
    window.save_tab = form.tab.index();
    window.save_pdf_one = form.pdf_one;
    window.save_tiff_one = form.tiff_one;
    window.save_quality = i32::from(form.quality);
    window.save_tiff_index = TIFF_ALL.iter().position(|t| *t == form.tiff).unwrap_or(1);
    window.save_folder = form.folder.as_str().into();
    window.save_visible = true;
    window.cards_locked = true;
    window.view_label = "".into();
    update_save_page(window, state);
}

/// What the Save page's boxes hold now.
fn save_form(window: &MainWindow) -> SaveForm {
    SaveForm {
        tab: SaveTab::ALL
            .get(window.save_tab)
            .copied()
            .unwrap_or(SaveTab::Pdf),
        pdf_one: window.save_pdf_one,
        tiff_one: window.save_tiff_one,
        quality: window.save_quality.clamp(10, 100) as u8,
        tiff: TIFF_ALL
            .get(window.save_tiff_index)
            .copied()
            .unwrap_or(TiffCompression::Lzw),
        folder: window.save_folder.clone(),
    }
}

/// The Save page's line about which scans, and the files it will write (ScanIt's own
/// `show_save_counts` / `show_files`).
pub fn update_save_page(window: &mut MainWindow, state: &SharedState) {
    let form = save_form(window);
    let (which, names) = {
        let st = lock(state);
        let Some(target) = st.save_target else {
            return;
        };
        let keys = save_keys(&st.session, target);
        let names = saving::output_names(&st.session, &keys);
        let which = match target {
            SaveTarget::One(_) => {
                format!("Saves {} only.", names.first().map_or("", String::as_str))
            }
            SaveTarget::Listed => {
                savepage::which_text(st.session.ticked().len(), st.session.listed().len())
            }
        };
        (which, names)
    };
    let paths = form.paths(&names);
    let lines: Vec<String> = paths
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    window.save_which = which;
    window.save_files_label = savepage::files_label(paths.len());
    window.save_files = lines;
    window.save_as_enabled = paths.len() == 1;
}

/// Closes the Save page; the view comes back.
pub fn close_save_page(window: &mut MainWindow, state: &SharedState) {
    {
        let mut st = lock(state);
        st.save_target = None;
        st.view = None;
    }
    window.save_visible = false;
    window.cards_locked = false;
    refresh_session(window, state);
}

/// Save (or Save As, with `path`): remembers the page's choices and writes the files; the page
/// closes when something was written (ScanIt's own `on_save_requested`).
pub fn save_go(window: &mut MainWindow, state: &SharedState, path: Option<&std::path::Path>) {
    let form = save_form(window);
    let choice = form.choice();
    let (keys, options) = {
        let mut st = lock(state);
        let Some(target) = st.save_target else {
            return;
        };
        let folder = form.folder();
        if !folder.as_os_str().is_empty() {
            st.folder = folder;
        }
        st.store.put_text(Setting::SaveChoice, choice.stored_name());
        st.store
            .put_text(Setting::JpegQuality, &form.quality.to_string());
        st.store
            .put_text(Setting::TiffCompression, saving::tiff_name(form.tiff));
        let folder = st.folder.to_string_lossy().into_owned();
        st.store.put_text(Setting::Folder, &folder);
        let options = SaveOptions {
            folder: st.folder.clone(),
            jpeg_quality: form.quality,
            tiff_compression: form.tiff,
        };
        (save_keys(&st.session, target), options)
    };
    if save_cards(window, state, &keys, choice, &options, path) {
        close_save_page(window, state);
    }
}

/// Save As: Windows' own Save window for the one file the page would write.
pub fn save_as(window: &mut MainWindow, state: &SharedState) {
    let form = save_form(window);
    let names = {
        let st = lock(state);
        let Some(target) = st.save_target else {
            return;
        };
        saving::output_names(&st.session, &save_keys(&st.session, target))
    };
    let paths = form.paths(&names);
    let [only] = paths.as_slice() else {
        return;
    };
    let file_type = form.choice().file_type();
    let ext = file_type.extension();
    let mut dialog = rfd::FileDialog::new()
        .set_title("Save As")
        .add_filter(file_type.label(), &[ext.trim_start_matches('.')])
        .set_parent(&Owner);
    if let Some(folder) = only.parent() {
        dialog = dialog.set_directory(folder);
    }
    if let Some(name) = only.file_name() {
        dialog = dialog.set_file_name(name.to_string_lossy());
    }
    let Some(mut path) = dialog.save_file() else {
        return;
    };
    let has_ext = path.extension().is_some_and(|e| {
        e.to_string_lossy()
            .eq_ignore_ascii_case(ext.trim_start_matches('.'))
    });
    if !has_ext {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(ext);
        path.set_file_name(name);
    }
    save_go(window, state, Some(&path));
}

/// Windows' own folder window, starting at `start`.
pub fn pick_folder(start: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("Save Scans To")
        .set_parent(&Owner);
    if !start.trim().is_empty() {
        dialog = dialog.set_directory(start.trim());
    }
    dialog
        .pick_folder()
        .map(|p| p.to_string_lossy().into_owned())
}

// ------------------------------------------------------------------ Settings and About

/// File > Settings: the program's few global options (ScanIt's own `settings_dialog`).
fn open_settings(window: &mut MainWindow, state: &SharedState) {
    let st = lock(state);
    let options = st.save_options();
    window.settings_remember = st.store.flag(Setting::RememberResolution, false);
    window.settings_folder = st.folder.to_string_lossy().as_ref().into();
    window.settings_quality = i32::from(options.jpeg_quality.clamp(10, 100));
    window.settings_tiff = TIFF_ALL
        .iter()
        .position(|t| *t == options.tiff_compression)
        .unwrap_or(1);
    window.settings_percent = format!("{:.2}", st.ruler_percent);
    drop(st);
    window.settings_visible = true;
}

pub fn settings_done(window: &mut MainWindow, state: &SharedState, ok: bool) {
    if !ok {
        window.settings_visible = false;
        return;
    }
    let Some(percent) = SettingsForm::parse_percent(&window.settings_percent) else {
        say(window, "The Percentage is not a number, e.g. 100.20");
        return;
    };
    let form = SettingsForm {
        remember_resolution: window.settings_remember,
        folder: window.settings_folder.trim().to_owned(),
        quality: window.settings_quality.clamp(10, 100) as u8,
        tiff: TIFF_ALL
            .get(window.settings_tiff)
            .copied()
            .unwrap_or(TiffCompression::Lzw),
        ruler_percent: percent,
    };
    {
        let mut st = lock(state);
        if !form.folder.is_empty() {
            st.folder = PathBuf::from(&form.folder);
        }
        let folder = st.folder.to_string_lossy().into_owned();
        st.store.put_text(Setting::Folder, &folder);
        st.store
            .put_text(Setting::JpegQuality, &form.quality.to_string());
        st.store
            .put_text(Setting::TiffCompression, saving::tiff_name(form.tiff));
        st.store
            .put_flag(Setting::RememberResolution, form.remember_resolution);
        if (form.ruler_percent - st.ruler_percent).abs() > f64::EPSILON {
            // rulers drawn from now on; old ones stay
            st.ruler_percent = form.ruler_percent;
            st.new_ruler = default_ruler(form.ruler_percent);
            st.store
                .put_text(Setting::RulerPercent, &format!("{:.2}", form.ruler_percent));
        }
    }
    window.settings_visible = false;
}

/// Help > About (ScanIt's own `about`).
fn about() {
    ask(
        &format!(
            "Scan+ {}\nA simple scanning program for Windows.\n\n\
             Icons: FatCow Farm-Fresh Web Icons, fatcow.com/free-icons (CC BY 3.0).\n\
             Interface: iced (iced.rs).",
            env!("CARGO_PKG_VERSION")
        ),
        Ask::Info,
    );
}

// ------------------------------------------------------------------ printing

/// The longest side of a picture made for the sheet preview.
const PREVIEW_MOST: f64 = 2000.0;

/// The Print window's state besides its controls.
struct PrintState {
    /// The cards that can be printed, in list order.
    pages: Vec<PrintPage>,
    /// The shown card, among them.
    current: Option<usize>,
    /// The ticked cards, among them.
    ticked: Vec<usize>,
    printers: Vec<String>,
    /// The driver settings chosen in this window, by printer.
    devmodes: HashMap<String, DevMode>,
    caps: Caps,
    sheet: usize,
    /// Pictures made for the sheet preview, by page, size, rulers and turn.
    previews: HashMap<(usize, u32, u32, bool, i32), Handle>,
    /// Where the dragged scan's top-left corner was on the paper when the drag began (pt).
    drag_from: Option<(f64, f64)>,
}

/// A card's finished picture for printing: a scan with or without its rulers, a whole bed with
/// the preview's corrections; `small` takes the view's reduced copy (for the sheet preview).
fn print_picture(
    window: &MainWindow,
    st: &AppState,
    key: CardKey,
    rulers: bool,
    small: bool,
) -> Option<Picture> {
    match key {
        CardKey::Batch(b) => {
            let batch = st.session.batch(b)?;
            let adjust = preview_adjust(window, st);
            Some(scanplus_raster::apply(
                if small { &batch.small } else { &batch.image },
                &adjust,
            ))
        }
        CardKey::Scan(s) => {
            let scan = st.session.scan(s)?;
            let picture = scanplus_raster::apply(
                if small { &scan.small } else { &scan.image },
                &scan.adjust(),
            );
            Some(if rulers {
                scan.with_rulers(&picture)
            } else {
                picture
            })
        }
    }
}

/// `picture` at exactly `w` x `h` (ScanIt's own `PrintScans.render`).
fn sized(picture: Picture, w: u32, h: u32) -> Picture {
    if (picture.width, picture.height) == (w, h) {
        picture
    } else {
        scanplus_raster::resized_lanczos(&picture, w.max(1), h.max(1))
    }
}

/// `picture` for the sheet preview: made smaller when `w` x `h` is, never bigger.
fn at_most(picture: Picture, w: u32, h: u32) -> Picture {
    if w >= picture.width || h >= picture.height {
        picture
    } else {
        sized(picture, w, h)
    }
}

/// The paper of `printer`; when the driver does not say, A4, and the window shows why.
fn paper_of(window: &mut MainWindow, printer: &str, mode: Option<&DevMode>) -> Caps {
    match winprint::caps(printer, mode) {
        Ok(caps) => {
            window.print_error.clear();
            caps
        }
        Err(message) => {
            window.print_error = message;
            Caps::A4
        }
    }
}

/// The millimetres a position box says: 0 while it is no number.
pub fn millimetres(text: &str) -> f64 {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, 2000.0)
}

/// File > Print, or a card menu's Print...: the Print window for every listed card (or that
/// one card) (ScanIt's own `print_scans` / `print_job`).
fn open_print(window: &mut MainWindow, state: &SharedState, only: Option<CardKey>) {
    if lock(state).job.is_some() {
        return;
    }
    let printers = winprint::printers();
    if printers.is_empty() {
        ask("No printer is installed on this computer.", Ask::Ok);
        return;
    }
    let (pages, current, ticked, form) = {
        let st = lock(state);
        let session = &st.session;
        let listed = only.map_or_else(|| session.listed(), |k| vec![k]);
        let pages: Vec<PrintPage> = listed
            .iter()
            .filter_map(|key| match *key {
                CardKey::Batch(b) => session.batch(b).map(|batch| PrintPage {
                    key: *key,
                    name: batch.file_name(),
                    pixels: (batch.image.width, batch.image.height),
                    dpi: f64::from(batch.info.dpi),
                }),
                CardKey::Scan(s) => session.scan(s).map(|scan| PrintPage {
                    key: *key,
                    name: scan.name.clone(),
                    pixels: scan.finished_size(),
                    dpi: scan.dpi,
                }),
            })
            .collect();
        if pages.is_empty() {
            return;
        }
        let ticks = if only.is_some() {
            Vec::new()
        } else {
            session.ticked()
        };
        let ticked: Vec<usize> = pages
            .iter()
            .enumerate()
            .filter(|(_, p)| ticks.contains(&p.key))
            .map(|(i, _)| i)
            .collect();
        let shown = session.shown().map(|s| CardKey::Scan(s.key));
        let current = pages.iter().position(|p| Some(p.key) == shown);
        let form = PrintForm::restored(&st.store, pages.len(), !ticked.is_empty());
        (pages, current, ticked, form)
    };
    let printer = if printers.contains(&form.printer) {
        form.printer.clone()
    } else {
        winprint::default_printer()
            .filter(|p| printers.contains(p))
            .or_else(|| printers.first().cloned())
            .unwrap_or_default()
    };
    let caps = paper_of(window, &printer, None);
    window.sheet_view = SheetView::default();
    window.sheet_drag = None;
    let n = pages.len();
    window.printer_items = printers
        .iter()
        .map(|p| String::from(p.as_str()))
        .collect::<Vec<_>>();
    window.printer_index = printers.iter().position(|p| *p == printer).unwrap_or(0);
    show_printer_info(window, &printer);
    window.print_all_label = format!("All scans ({n})");
    window.print_ticked_label = format!("Ticked scans ({})", ticked.len());
    window.print_ticked_enabled = !ticked.is_empty();
    window.print_current_label = current.and_then(|i| pages.get(i)).map_or_else(
        || "Current scan".to_owned(),
        |p| format!("Current scan ({})", p.name),
    );
    window.print_current_enabled = current.is_some();
    window.print_count = n as i32;
    window.print_range = match form.range_mode {
        scanplus_print::RangeMode::All => 0,
        scanplus_print::RangeMode::Ticked => 1,
        scanplus_print::RangeMode::Current => 2,
        scanplus_print::RangeMode::Range => 3,
    };
    window.print_first = 1;
    window.print_last = n as i32;
    window.subset_index = SUBSETS.iter().position(|s| *s == form.subset).unwrap_or(0);
    window.print_reverse = form.reverse;
    window.print_copies = 1;
    window.print_collate = form.collate;
    window.scale_items = ScaleChoice::list_labels().into_iter().collect::<Vec<_>>();
    window.scale_index = form.scale.list_index();
    if let ScaleChoice::Percent(value) = form.scale {
        window.print_percent = format!("{value}");
    }
    window.arrange_items = scanplus_print::ARRANGE
        .iter()
        .map(|k| arrange_label(*k))
        .collect::<Vec<_>>();
    window.arrange_index = scanplus_print::ARRANGE
        .iter()
        .position(|k| *k == form.per_sheet)
        .unwrap_or(0);
    window.rotate_items = ROTATIONS
        .iter()
        .map(|d| String::from(rotation_label(*d)))
        .collect::<Vec<_>>();
    window.rotate_index = ROTATIONS
        .iter()
        .position(|d| *d == form.rotate)
        .unwrap_or(0);
    window.print_auto_rotate = form.auto_rotate;
    window.print_auto_center = form.auto_center;
    window.print_pos_x = format!("{:.1}", form.position_mm.0);
    window.print_pos_y = format!("{:.1}", form.position_mm.1);
    window.resolution_items = std::iter::once("As scanned".to_owned())
        .chain(RESOLUTIONS.iter().map(|d| format!("{d} dpi")))
        .collect::<Vec<_>>();
    window.resolution_index = RESOLUTIONS
        .iter()
        .position(|d| *d == form.resolution)
        .map_or(0, |i| i + 1);
    window.what_index = if form.rulers { 0 } else { 1 };
    lock(state).print = Some(PrintState {
        pages,
        current,
        ticked,
        printers,
        devmodes: HashMap::new(),
        caps,
        sheet: 0,
        previews: HashMap::new(),
        drag_from: None,
    });
    window.print_visible = true;
    update_print(window, state);
}

/// The lines of the Subset list.
const SUBSETS: [scanplus_print::Subset; 3] = [
    scanplus_print::Subset::All,
    scanplus_print::Subset::Odd,
    scanplus_print::Subset::Even,
];

/// What the Print window's controls hold now.
fn print_form(window: &MainWindow, ps: &PrintState) -> PrintForm {
    PrintForm {
        printer: ps
            .printers
            .get(window.printer_index)
            .cloned()
            .unwrap_or_default(),
        range_mode: match window.print_range {
            1 => scanplus_print::RangeMode::Ticked,
            2 => scanplus_print::RangeMode::Current,
            3 => scanplus_print::RangeMode::Range,
            _ => scanplus_print::RangeMode::All,
        },
        first: window.print_first.max(1) as usize,
        last: window.print_last.max(1) as usize,
        subset: SUBSETS
            .get(window.subset_index)
            .copied()
            .unwrap_or_default(),
        reverse: window.print_reverse,
        copies: window.print_copies.clamp(1, 999),
        collate: window.print_collate,
        scale: ScaleChoice::from_list(window.scale_index, &window.print_percent),
        per_sheet: scanplus_print::ARRANGE
            .get(window.arrange_index)
            .copied()
            .unwrap_or(1),
        rotate: ROTATIONS.get(window.rotate_index).copied().unwrap_or(0),
        auto_rotate: window.print_auto_rotate,
        auto_center: window.print_auto_center,
        position_mm: (
            millimetres(&window.print_pos_x),
            millimetres(&window.print_pos_y),
        ),
        resolution: window
            .resolution_index
            .checked_sub(1)
            .and_then(|i| RESOLUTIONS.get(i).copied())
            .unwrap_or(0),
        rulers: window.what_index == 0,
    }
}

/// Where the paper stands in the preview: pixels per point, then its top left corner.
fn sheet_place(window: &MainWindow, ps: &PrintState) -> (f64, f64, f64) {
    let fit = window.sheet_view.fit(ps.caps.paper);
    (
        f64::from(fit.scale),
        f64::from(fit.offset.0),
        f64::from(fit.offset.1),
    )
}

/// The sheet preview is looked at in another way: magnified, pushed.
pub fn sheet_looked(
    window: &mut MainWindow,
    state: &SharedState,
    change: impl FnOnce(&mut SheetView, (f64, f64)),
) {
    let Some(paper) = lock(state).print.as_ref().map(|ps| ps.caps.paper) else {
        return;
    };
    change(&mut window.sheet_view, paper);
    update_print(window, state);
}

/// Lays the chosen scans out on the paper and draws the sheet shown (ScanIt's own
/// `update_preview`).
pub fn update_print(window: &mut MainWindow, state: &SharedState) {
    let mut st = lock(state);
    let Some(mut ps) = st.print.take() else {
        return;
    };
    let form = print_form(window, &ps);
    let (sheets, chosen) = form.sheets(&ps.pages, ps.current, &ps.ticked, ps.caps.printable);
    ps.sheet = ps.sheet.min(sheets.len().saturating_sub(1));
    let (pw, ph) = ps.caps.paper;
    // another paper may have other limits
    window.sheet_view.pan_by((0.0, 0.0), ps.caps.paper);
    let (s, ox, oy) = sheet_place(window, &ps);
    window.paper = Area {
        x: ox as f32,
        y: oy as f32,
        w: (pw * s) as f32,
        h: (ph * s) as f32,
    };
    let (ax, ay, aw, ah) = ps.caps.printable;
    window.printable = Area {
        x: (ox + ax * s) as f32,
        y: (oy + ay * s) as f32,
        w: (aw * s) as f32,
        h: (ah * s) as f32,
    };
    window.paper_w_label = scanplus_print::fmt_mm(pw);
    window.paper_h_label = scanplus_print::fmt_mm(ph);
    // on a scaled screen the pictures are made for its own pixels
    let sharp = f64::from(window.scale_factor).clamp(1.0, 4.0);
    let mut items = Vec::new();
    if let Some(sheet) = sheets.get(ps.sheet) {
        for pl in &sheet.placements {
            let (x, y, w, h) = pl.rect;
            let (iw, ih) = if pl.rotation % 180 != 0 {
                (h, w)
            } else {
                (w, h)
            };
            let fine = f64::from(sheetview::fitted(ps.caps.paper).scale)
                * f64::from(window.sheet_view.detail())
                * sharp;
            let fine = fine.min(PREVIEW_MOST / iw.max(ih).max(1.0));
            let side = |points: f64| ((points * fine).round() as u32).max(1);
            let (pw_px, ph_px) = (side(iw), side(ih));
            let Some(page) = ps.pages.get(pl.page) else {
                continue;
            };
            let key = (pl.page, pw_px, ph_px, form.rulers, pl.rotation);
            if !ps.previews.contains_key(&key)
                && let Some(picture) = print_picture(window, &st, page.key, form.rulers, true)
            {
                if ps.previews.len() > 40 {
                    ps.previews.clear();
                }
                let small = at_most(picture, pw_px, ph_px);
                let raster = Raster::of(&small).rotated(pl.rotation);
                let made = render::handle(raster.width as u32, raster.height as u32, &raster.rgb);
                ps.previews.insert(key, made);
            }
            let Some(picture) = ps.previews.get(&key) else {
                continue;
            };
            items.push(PreviewItem {
                x: (ox + x * s) as f32,
                y: (oy + y * s) as f32,
                w: (w * s) as f32,
                h: (h * s) as f32,
                picture: picture.clone(),
            });
        }
    }
    window.preview_items = items;
    let n = sheets.len();
    window.sheet_label = format!("{} of {n}", if n > 0 { ps.sheet + 1 } else { 0 });
    window.sheet_back_enabled = ps.sheet > 0;
    window.sheet_on_enabled = ps.sheet + 1 < n;
    let info = sheets
        .get(ps.sheet)
        .and_then(|sh| sh.placements.first())
        .and_then(|pl| ps.pages.get(pl.page))
        .map_or_else(
            || "-".to_owned(),
            |page| {
                let (w, h) = scanplus_print::size_points(page.pixels, page.dpi);
                format!(
                    "{} \u{d7} {} mm ({} dpi)",
                    scanplus_print::fmt_mm(w),
                    scanplus_print::fmt_mm(h),
                    dpi_text(page.dpi)
                )
            },
        );
    window.print_scan_info = info;
    window.print_paper_info = format!(
        "{} \u{d7} {} mm",
        scanplus_print::fmt_mm(pw),
        scanplus_print::fmt_mm(ph)
    );
    window.resolution_enabled = form.resolution_applies();
    window.print_ok_enabled = !chosen.is_empty() && !ps.printers.is_empty();
    st.print = Some(ps);
}

/// Another printer was chosen: its paper.
pub fn printer_chosen(window: &mut MainWindow, state: &SharedState) {
    {
        let mut st = lock(state);
        let Some(ps) = st.print.as_mut() else {
            return;
        };
        let name = ps
            .printers
            .get(window.printer_index)
            .cloned()
            .unwrap_or_default();
        ps.caps = paper_of(window, &name, ps.devmodes.get(&name));
        show_printer_info(window, &name);
    }
    update_print(window, state);
}

/// The Status and Type lines of the Print window (ScanIt's own `_printer_changed`).
fn show_printer_info(window: &mut MainWindow, printer: &str) {
    let (status, kind) = if printer.is_empty() {
        ("No printer installed".to_owned(), String::new())
    } else {
        match winprint::printer_info(printer) {
            Some((bits, kind)) => (
                crate::printjob::printer_status_label(bits).to_owned(),
                if kind.is_empty() {
                    printer.to_owned()
                } else {
                    kind
                },
            ),
            None => ("-".to_owned(), printer.to_owned()),
        }
    };
    window.printer_status = status;
    window.printer_type = kind;
}

/// A press at `(px, py)` of the sheet preview: on the first scan of the shown sheet, a drag
/// of it begins when it can be placed by hand.
pub fn print_drag_start(window: &mut MainWindow, state: &SharedState, px: f32, py: f32) {
    let mut st = lock(state);
    let Some(ps) = st.print.as_mut() else {
        return;
    };
    let form = print_form(window, ps);
    let (sheets, _) = form.sheets(&ps.pages, ps.current, &ps.ticked, ps.caps.printable);
    let (s, ox, oy) = sheet_place(window, ps);
    let (px, py) = (f64::from(px), f64::from(py));
    ps.drag_from = sheets
        .get(ps.sheet)
        .and_then(|sh| sh.placements.first())
        .filter(|_| window.print_free())
        .filter(|pl| {
            let (x, y, w, h) = pl.rect;
            (ox + x * s..=ox + (x + w) * s).contains(&px)
                && (oy + y * s..=oy + (y + h) * s).contains(&py)
        })
        .map(|pl| (pl.rect.0, pl.rect.1));
}

/// The mouse went `(dx, dy)` preview pixels since the drag began: the scan's position follows,
/// never left of or above the paper (ScanIt's own `_dragged`).
pub fn print_drag(window: &mut MainWindow, state: &SharedState, dx: f32, dy: f32) {
    let position = {
        let st = lock(state);
        let Some(ps) = st.print.as_ref() else {
            return;
        };
        let Some((x, y)) = ps.drag_from else {
            return;
        };
        let (s, _, _) = sheet_place(window, ps);
        if !(s.is_finite() && s > 0.0 && dx.is_finite() && dy.is_finite()) {
            return;
        }
        let k = scanplus_core::model::MM_PER_INCH / 72.0;
        (
            ((x + f64::from(dx) / s) * k).max(0.0),
            ((y + f64::from(dy) / s) * k).max(0.0),
        )
    };
    window.print_pos_x = format!("{:.1}", position.0);
    window.print_pos_y = format!("{:.1}", position.1);
    update_print(window, state);
}

/// The printer driver's own settings window (ScanIt's own `_properties`).
pub fn printer_properties(window: &mut MainWindow, state: &SharedState) {
    let (name, before) = {
        let st = lock(state);
        let Some(ps) = st.print.as_ref() else {
            return;
        };
        let name = ps
            .printers
            .get(window.printer_index)
            .cloned()
            .unwrap_or_default();
        let before = ps.devmodes.get(&name).cloned();
        (name, before)
    };
    match winprint::driver_dialog(&name, before.as_ref()) {
        Ok(Some(mode)) => {
            if let Some(copies) = mode.get(DevField::Copies).filter(|c| *c > 0) {
                window.print_copies = i32::from(copies);
            }
            if let Some(collate) = mode.get(DevField::Collate) {
                window.print_collate = collate == 1;
            }
            {
                let mut st = lock(state);
                if let Some(ps) = st.print.as_mut() {
                    ps.caps = paper_of(window, &name, Some(&mode));
                    ps.devmodes.insert(name, mode);
                }
            }
            update_print(window, state);
        }
        Ok(None) => {}
        Err(message) => window.print_error = message,
    }
}

/// First, previous, next or last sheet.
pub fn sheet_step(window: &mut MainWindow, state: &SharedState, step: i32) {
    {
        let mut st = lock(state);
        let Some(ps) = st.print.as_mut() else {
            return;
        };
        ps.sheet = match step {
            0 => 0,
            1 => ps.sheet.saturating_sub(1),
            2 => ps.sheet.saturating_add(1),
            _ => usize::MAX,
        };
    }
    update_print(window, state);
}

/// Print (or Cancel) in the Print window: the sheets go to the printer, each scan drawn with
/// its own pixels (ScanIt's own `print_sheets`).
pub fn print_done(window: &mut MainWindow, state: &SharedState, ok: bool) {
    let Some(ps) = lock(state).print.take() else {
        window.print_visible = false;
        return;
    };
    window.print_visible = false;
    if !ok {
        return;
    }
    if printing() {
        say(
            window,
            "Still printing: wait for it to end, or press Esc to stop it.",
        );
        return;
    }
    let form = print_form(window, &ps);
    form.keep(&mut lock(state).store);
    let (sheets, _) = form.sheets(&ps.pages, ps.current, &ps.ticked, ps.caps.printable);
    let sheets = scanplus_print::with_copies(&sheets, form.options());
    let Some(title) = sheets
        .first()
        .and_then(|sh| sh.placements.first())
        .and_then(|pl| ps.pages.get(pl.page))
        .map(|p| p.name.clone())
    else {
        return;
    };
    let mode = ps.devmodes.get(&form.printer);
    let job = match winprint::Job::start(&form.printer, mode, &title, None) {
        Ok(job) => job,
        Err(message) => {
            ask(&message, Ask::Ok);
            return;
        }
    };
    let run = PrintRun {
        job,
        sheets,
        pages: ps.pages,
        rulers: form.rulers,
        printer: form.printer,
        next: 0,
        last: None,
    };
    PRINT_RUN.with(|cell| *cell.borrow_mut() = Some(run));
    window.printing = true;
    window.progress_visible = true;
    window.progress_fraction = 0.0;
    later::post(print_step);
}

/// A print job under way: one sheet goes to the printer a tick, so the window keeps answering
/// and Escape can stop it (PDF Touch+'s own `PrintRun`). It holds the printer's device
/// context, so it stays on the window's thread.
struct PrintRun {
    job: winprint::Job,
    sheets: Vec<scanplus_print::Sheet>,
    pages: Vec<PrintPage>,
    rulers: bool,
    printer: String,
    /// The sheet sent next.
    next: usize,
    /// The last picture made, by page and size: the copies of a scan reuse it.
    last: Option<((usize, u32, u32), Raster)>,
}

thread_local! {
    /// The print job under way.
    static PRINT_RUN: RefCell<Option<PrintRun>> = const { RefCell::new(None) };
}

/// Is a print job under way?
fn printing() -> bool {
    PRINT_RUN.with(|cell| cell.borrow().is_some())
}

/// Sends the next sheet; after the last one, ends the job.
fn print_step(window: &mut MainWindow, state: &SharedState) {
    let Some(mut run) = PRINT_RUN.with(|cell| cell.borrow_mut().take()) else {
        return;
    };
    let Some(sheet) = run.sheets.get(run.next).cloned() else {
        print_ended(window);
        let (done, printer) = (run.next, run.printer.clone());
        run.job.finish();
        say(window, &format!("{done} sheet(s) sent to {printer}."));
        return;
    };
    if let Err(message) = run.job.begin_sheet() {
        print_ended(window);
        run.job.abort();
        ask(&message, Ask::Ok);
        return;
    }
    let device_dpi = run.job.caps().dpi.0;
    for pl in &sheet.placements {
        let Some(page) = run.pages.get(pl.page) else {
            continue;
        };
        let (w, h) = scanplus_print::print_pixels(*pl, page.pixels, device_dpi);
        let key = (pl.page, w, h);
        let raster = match run.last.take() {
            Some((k, r)) if k == key => r,
            _ => {
                let picture = {
                    let st = lock(state);
                    print_picture(window, &st, page.key, run.rulers, false)
                };
                let Some(picture) = picture else {
                    continue;
                };
                Raster::of(&sized(picture, w, h))
            }
        };
        run.job.draw(&raster.clone().rotated(pl.rotation), pl.rect);
        run.last = Some((key, raster));
    }
    run.job.end_sheet();
    run.next += 1;
    let total = run.sheets.len().max(1);
    window.progress_fraction = run.next as f32 / total as f32;
    window.status_text = format!(
        "Printing sheet {} of {total} to {}...  (Esc stops)",
        run.next, run.printer
    );
    PRINT_RUN.with(|cell| *cell.borrow_mut() = Some(run));
    // the window draws and answers between two sheets
    later::after(Duration::from_millis(15), print_step);
}

/// Cancel or Escape while printing: what was sent stays sent, the rest is thrown away.
pub fn print_cancel(window: &mut MainWindow) {
    let Some(run) = PRINT_RUN.with(|cell| cell.borrow_mut().take()) else {
        return;
    };
    print_ended(window);
    let done = run.next;
    run.job.abort();
    say(window, &format!("Printing stopped after {done} sheet(s)."));
}

/// The progress window goes.
fn print_ended(window: &mut MainWindow) {
    window.printing = false;
    window.progress_visible = false;
}

// ------------------------------------------------------------------ the keyboard

/// A key no control took (ScanIt's own shortcuts): while a question, the Print window or the
/// Save page is open, Escape closes it and other keys are left to it.
pub fn shortcut(window: &mut MainWindow, state: &SharedState, key: Key, mods: Mods) {
    let escape = key == Key::Named(Named::Escape);
    if window.number_visible {
        if escape {
            number_done(window, state, false);
        }
    } else if window.settings_visible {
        if escape {
            settings_done(window, state, false);
        }
    } else if window.print_visible {
        if escape {
            print_done(window, state, false);
        }
    } else if escape && printing() {
        print_cancel(window);
    } else if escape && window.save_visible {
        close_save_page(window, state);
    } else if let Some(action) = keymap::action_for(key, mods) {
        dispatch(window, action, state);
    }
}

/// Whether the list may be emptied: nothing unsaved, or the person saved it as one PDF or
/// let it go (ScanIt's own `maybe_discard`).
pub fn maybe_discard(window: &mut MainWindow, state: &SharedState) -> bool {
    let unsaved = lock(state).session.unsaved();
    if unsaved.is_empty() {
        return true;
    }
    match ask(
        &format!(
            "{} scan(s) are not saved. Save them as one PDF now?

Yes: save them, No: leave them unsaved, Cancel: go back.",
            unsaved.len()
        ),
        Ask::SaveDiscardCancel,
    ) {
        Answer::Yes => {
            let keys: Vec<CardKey> = unsaved.into_iter().map(CardKey::Scan).collect();
            let options = lock(state).save_options();
            save_cards(window, state, &keys, SaveChoice::PdfOne, &options, None)
        }
        Answer::No => true,
        Answer::Cancel => false,
    }
}

/// File > Close: removes every scan and group (asks when some are not saved).
fn close_session(window: &mut MainWindow, state: &SharedState) {
    if lock(state).job.is_some() || lock(state).session.is_empty() {
        return;
    }
    if !maybe_discard(window, state) {
        return;
    }
    {
        let mut st = lock(state);
        st.session.close();
        st.crop = st.bed();
    }
    window.crop_size_index = 0;
    set_crop_fields(window, state);
    refresh_session(window, state);
    say(window, "Closed: the list is empty.");
}

// ------------------------------------------------------------------ scanning

/// Starts a scan of `request` on the opened scanner, reporting progress to the window.
fn start_job(window: &mut MainWindow, state: &SharedState, kind: JobKind) {
    let device_index = window.device_index;
    let Some((_, Ok(scanner))) = open_nth_device(demo_only(), device_index) else {
        say(window, "No scanner is ready.");
        log_line("scanner could not be opened for scanning");
        return;
    };
    let (request, live) = match kind {
        JobKind::Preview { settings, .. } => (settings.request(true), true),
        JobKind::Scan { settings, .. } => (settings.request(false), false),
    };

    let on_progress = move |p: ScanProgress| {
        later::post(move |window, state| {
            window.progress_visible = true;
            window.progress_fraction = p.fraction as f32;
            if !live {
                return;
            }
            // the part scanned so far, kept in its place on the bed (ScanIt's own `show_live`)
            // turned and mirrored as the scans will be, like the preview it becomes
            let (turn, shown) = {
                let mut st = lock(state);
                st.view = None;
                let turn = Adjustments {
                    rotation: st.rotation,
                    mirror: st.mirror,
                    ..Adjustments::default()
                };
                (turn, st.shown())
            };
            let (image, size) = render::live_thumbnail(&p.partial, p.total_lines, |whole| {
                scanplus_raster::apply(whole, &turn)
            });
            let full_h = p.total_lines.max(p.partial.height);
            let full_w = if shown.turns % 2 == 1 {
                full_h
            } else {
                p.partial.width
            };
            window.view_image = Some(image);
            window.has_image = true;
            window.show_crop = true;
            window.pane.picture_w = size.0 as f32;
            window.pane.picture_h = size.1 as f32;
            window.pane.picture_full_w = full_w as f32;
            let (w, h) = shown.size();
            set_bed(window, w, h);
            window.pane.settle();
        });
    };

    let on_done = move |result: Result<Vec<Picture>, ScanError>| {
        later::post(move |window, state| finish_scan(window, state, result));
    };

    let job = ScanJob::start(scanner, request, on_progress, on_done);
    {
        let mut st = lock(state);
        st.job = Some(job);
        st.job_kind = Some(kind);
    }
    window.progress_visible = true;
    window.progress_fraction = 0.0;
    say(window, if live { "Previewing..." } else { "Scanning..." });
    refresh_commands(window, state);
}

/// The Prescan bar's button: starts a prescan or full scan of the whole bed, or (while one
/// runs) cancels it (ScanIt's own `start_preview` / `abort`).
pub fn start_or_abort(window: &mut MainWindow, state: &SharedState) {
    if let Some(job) = &lock(state).job {
        job.cancel();
        return;
    }
    let kind = {
        let mut st = lock(state);
        if st.capabilities.is_none() {
            return;
        }
        st.session.show_preview();
        JobKind::Preview {
            full: st.mode.is_full(),
            settings: scan_settings(window, &st),
        }
    };
    refresh_session(window, state);
    start_job(window, state, kind);
}

/// Adds the crop box to a group: cut out of its full scan, or scanned again (at `dpi`, the
/// last one when `None`) after its prescan; cut out of the prescan too when that is fine
/// enough (ScanIt's own `add_from`).
pub fn add_from(window: &mut MainWindow, state: &SharedState, key: BatchKey, dpi: Option<u32>) {
    if lock(state).job.is_some() {
        return;
    }
    let (settings, scanner, cut) = {
        let mut st = lock(state);
        let Some(batch) = st.session.batch(key).cloned() else {
            return;
        };
        st.session.show(CardKey::Batch(key));
        if let Some(dpi) = dpi.filter(|_| !batch.full) {
            st.scan_dpi = dpi;
            st.store.put_text(Setting::ScanResolution, &dpi.to_string());
        }
        let mut settings = scan_settings(window, &st);
        if batch.full {
            settings.preview_dpi = batch.info.dpi;
            settings.scan_dpi = batch.info.dpi;
        } else {
            settings.scan_dpi = st.scan_dpi;
        }
        let wanted = settings.request(false);
        let cut = (batch.full
            || (batch.info.dpi >= settings.scan_dpi
                && batch.info.mode == wanted.mode
                && batch.info.source == settings.source))
            .then(|| {
                scanplus_raster::from_preview(
                    &batch.image,
                    f64::from(batch.info.dpi),
                    settings.crop,
                    f64::from(settings.scan_dpi),
                )
            });
        (settings, st.scanner_name(), cut.map(|c| (c, batch.full)))
    };
    if let Some((image, full)) = cut {
        lock(state).session.add_scan(
            image,
            f64::from(settings.scan_dpi),
            &stamp_name(clock::now()),
            &scanner,
            settings,
            Some(key),
            false,
        );
        let unsaved = lock(state).session.unsaved().len();
        say(
            window,
            &if full {
                format!(
                    "Cut out of group {}. {unsaved} scan(s) not saved yet.",
                    key.0
                )
            } else {
                format!(
                    "Taken from the preview (no new scan needed). {unsaved} scan(s) not saved yet."
                )
            },
        );
        refresh_session(window, state);
        return;
    }
    if lock(state).capabilities.is_none() {
        say(window, "No scanner is ready.");
        return;
    }
    refresh_session(window, state);
    start_job(
        window,
        state,
        JobKind::Scan {
            settings,
            batch: Some(key),
        },
    );
}

/// A scan has finished, been cancelled with nothing in yet, or failed (ScanIt's own
/// `on_scanned`): a prescan or full scan makes a new group, a scan of the crop box joins its
/// group.
fn finish_scan(
    window: &mut MainWindow,
    state: &SharedState,
    result: Result<Vec<Picture>, ScanError>,
) {
    let (stopped, kind) = {
        let mut st = lock(state);
        let stopped = st.job.as_ref().is_some_and(ScanJob::is_cancelled);
        st.job = None;
        (stopped, st.job_kind.take())
    };
    window.progress_visible = false;
    lock(state).view = None;
    if matches!(result, Ok(_) | Err(ScanError::Cancelled)) {
        // it answered: whatever was stuck before is gone
        lock(state).scanner_stuck = false;
        window.scanner_stuck = false;
    }
    match (result, kind) {
        (Ok(images), Some(JobKind::Preview { full, settings })) => {
            if let Some(picture) = images.into_iter().next() {
                let key = {
                    let mut st = lock(state);
                    let request = settings.request(true);
                    let dpi = st
                        .capabilities
                        .as_ref()
                        .map_or(request.dpi, |c| c.nearest_resolution(request.dpi));
                    let info = PreviewInfo {
                        dpi,
                        mode: request.mode,
                        source: request.source,
                    };
                    let adjust = preview_adjust(window, &st);
                    st.session
                        .add_batch(picture, info, full, clock::now(), &adjust)
                };
                let auto = CropSize::ALL.get(window.crop_size_index) == Some(&CropSize::Auto);
                refresh_session(window, state);
                if auto {
                    find_originals(window, state);
                }
                let stopped = if stopped {
                    " (stopped: only the part scanned so far)"
                } else {
                    ""
                };
                say(
                    window,
                    &format!(
                        "Group {} done{stopped}. Draw the crop box, then press the + on its card.",
                        key.0
                    ),
                );
            }
        }
        (Ok(images), Some(JobKind::Scan { settings, batch })) => {
            let scanner = lock(state).scanner_name();
            for picture in images {
                lock(state).session.add_scan(
                    picture,
                    f64::from(settings.scan_dpi),
                    &stamp_name(clock::now()),
                    &scanner,
                    settings,
                    batch,
                    false,
                );
            }
            let unsaved = lock(state).session.unsaved().len();
            say(
                window,
                &format!("Scan done. {unsaved} scan(s) not saved yet."),
            );
        }
        (Ok(_), None) => {}
        (Err(ScanError::Cancelled), _) => say(window, "Stopped."),
        (Err(ScanError::Failed(message)), _) => {
            log_line(&format!("scan failed: {message}"));
            say(window, &message);
            ask(&message, Ask::Ok);
        }
        (Err(ScanError::Stuck(message)), _) => {
            log_line(&format!("scan failed, scanner silent: {message}"));
            lock(state).scanner_stuck = true;
            window.scanner_stuck = true;
            let message = format!(
                "{message}\n\nThe scanner does not answer now. Press the warning sign in the \
                 status bar (or Refresh) to reset it; if that does not help, switch it off and on."
            );
            say(
                window,
                "The scanner does not answer. Press the warning sign to reset it.",
            );
            ask(&message, Ask::Ok);
        }
    }
    refresh_session(window, state);
    let tool = lock(state).tool;
    set_tool(window, state, tool);
}

/// Finds the originals on the bed from the group in the preview and draws the crop box around
/// them (ScanIt's own `auto_crop_now`).
fn find_originals(window: &mut MainWindow, state: &SharedState) {
    let found = {
        let st = lock(state);
        let Some(batch) = st.session.current() else {
            drop(st);
            say(
                window,
                "Press Prescan first, then the originals can be found.",
            );
            window.crop_size_index = 2;
            return;
        };
        let small = &batch.small;
        let dpi = f64::from(batch.info.dpi) * f64::from(small.width)
            / f64::from(batch.image.width.max(1));
        scanplus_raster::auto_crop(small, dpi.max(1.0), 24, 1.0).map(|a| (a, st.bed()))
    };
    let Some((area, bed)) = found else {
        say(window, "Nothing found on the scanner bed.");
        return;
    };
    lock(state).crop = area.clamped(bed.w, bed.h);
    window.crop_size_index = 2;
    set_crop_fields(window, state);
}

/// The Color section changed: the preview and the groups' cards are drawn again a moment
/// later (ScanIt's own `on_adjust_changed`); only new scans get the new colours.
pub fn adjust_changed() {
    let mine = ADJUSTED.fetch_add(1, Ordering::Relaxed) + 1;
    later::after(
        Duration::from_millis(ADJUST_DELAY_MS),
        move |window, state| {
            if ADJUSTED.load(Ordering::Relaxed) != mine {
                return;
            }
            {
                let mut st = lock(state);
                let adjust = preview_adjust(window, &st);
                st.session.refresh_batch_thumbs(&adjust);
            }
            refresh_cards(window, state);
            show_view(window, state);
            update_crop_info(window, state);
        },
    );
}

/// The Filter section changed: it goes to the preview and the next scans, and to the ticked
/// scans (or the one shown), only the setting that was changed (`AGENTS.md` değişmez 4).
pub fn filter_changed(window: &mut MainWindow, state: &SharedState) {
    let descreen = window.descreen;
    let sharpen = sharpen_of(window.sharpen_index);
    let changed = {
        let mut st = lock(state);
        let (old_descreen, old_sharpen) = st.filter_shown;
        st.filter_shown = (descreen, sharpen);
        let change = if descreen != old_descreen {
            Some(FilterChange::Descreen(descreen))
        } else if sharpen != old_sharpen {
            Some(FilterChange::Sharpen(sharpen))
        } else {
            None
        };
        change.map_or(0, |c| st.session.apply_filter(c))
    };
    if changed > 0 {
        say(window, &format!("Filter changed on {changed} scan(s)."));
    }
    refresh_session(window, state);
    adjust_changed();
}

/// Stops a running scan and writes the settings the window holds (ScanIt's own `closeEvent`
/// and `save_settings`).
pub fn stop_and_remember(window: &mut MainWindow, state: &SharedState) {
    let mut st = lock(state);
    if let Some(job) = &st.job {
        job.cancel();
    }
    st.store.put_text(
        Setting::Splitter3,
        &format!("{},{}", window.left_width, window.right_width),
    );
    if let Some(place) = placement::window_place(WINDOW_TITLE) {
        st.store.put_text(Setting::Geometry, &place.stored());
    }
    let mut opened = Vec::new();
    if window.filter_opened {
        opened.push(Part::Filter.stored_name().to_owned());
    }
    if window.crop_opened {
        opened.push(Part::Crop.stored_name().to_owned());
    }
    if window.color_opened {
        opened.push(Part::Color.stored_name().to_owned());
    }
    st.store.put_list(Setting::OpenSections, opened);
    let folder = st.folder.to_string_lossy().into_owned();
    st.store.put_text(Setting::Folder, &folder);
    let adjust = ui_adjust(window, &st);
    keep::save_adjustments(&mut st.store, &adjust);
    keep::save_mode(&mut st.store, adjust.mode);
}

/// The folder scans are saved to when none was chosen: `Pictures\Scan+`.
fn default_folder() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("Pictures")
        .join(FOLDER)
}

/// The window and the session as the program starts. `store` holds the settings.
pub fn open(demo_only: bool, store: Store) -> (MainWindow, SharedState) {
    DEMO_ONLY.store(demo_only, Ordering::Relaxed);
    let mut owned = MainWindow::new();
    let window = &mut owned;
    let folder = store
        .text(Setting::Folder)
        .filter(|f| !f.trim().is_empty())
        .map_or_else(default_folder, PathBuf::from);
    // the default is "Scan | 300 dpi"; the last one only when the settings say to keep it
    // (ScanIt's own `_load_settings`)
    let ruler_percent = store
        .float(Setting::RulerPercent, 100.0)
        .clamp(1.0, 10_000.0);
    let remember = store.flag(Setting::RememberResolution, false);
    let scan_dpi = store.int(Setting::ScanResolution, 300).max(1) as u32;
    let mode = if remember {
        let dpi = store.int(Setting::PreviewResolution, 300).max(1) as u32;
        if store.flag(Setting::FullScan, true) {
            PrescanMode::Full(dpi)
        } else {
            PrescanMode::Preview(dpi)
        }
    } else {
        PrescanMode::Full(300)
    };
    let state: SharedState = Arc::new(Mutex::new(AppState {
        store,
        capabilities: None,
        device_info: None,
        crop: Rect::new(0.0, 0.0, FALLBACK_BED.0, FALLBACK_BED.1),
        crop_drag: None,
        mode,
        scan_dpi,
        job: None,
        job_kind: None,
        tool: Tool::Select,
        session: Session::new(),
        rotation: Rotation::None,
        mirror: false,
        filter_shown: (false, Sharpen::None),
        folder,
        save_target: None,
        print: None,
        view: None,
        view_base: None,
        view_scale: 1.0,
        gestures: Gestures::default(),
        shift: false,
        resize_line: false,
        new_ruler: default_ruler(ruler_percent),
        ruler_percent,
        rust_menu: Vec::new(),
        angle_shown: false,
        number: None,
        scanner_stuck: false,
        resetting: false,
    }));

    window.mode_items = [ColorMode::Color, ColorMode::Gray, ColorMode::BlackWhite]
        .map(|m| m.label().to_owned())
        .to_vec();
    window.sharpen_items = [Sharpen::None, Sharpen::Light, Sharpen::Strong]
        .map(|s| s.label().to_owned())
        .to_vec();
    window.crop_size_items = CropSize::ALL.iter().map(|c| c.label().to_owned()).collect();
    window.balance_items = [
        ColorBalance::None,
        ColorBalance::Neutral,
        ColorBalance::White,
    ]
    .map(|b| b.label().to_owned())
    .to_vec();
    window.tiff_items = TIFF_ALL.iter().map(|t| t.label().to_owned()).collect();
    restore(window, &mut lock(&state));
    refresh_devices(window, &state);
    refresh_session(window, &state);
    (owned, state)
}

/// The sections, the column widths, the corrections and the mode of last time (ScanIt's own
/// `_load_settings`).
fn restore(window: &mut MainWindow, st: &mut AppState) {
    let opened: Vec<Part> = st
        .store
        .list(Setting::OpenSections)
        .iter()
        .filter_map(|s| Part::parse(s))
        .collect();
    window.filter_opened = opened.contains(&Part::Filter);
    window.crop_opened = opened.contains(&Part::Crop);
    window.color_opened = opened.contains(&Part::Color);
    if let Some(sizes) = st.store.text(Setting::Splitter3) {
        let mut parts = sizes
            .split(',')
            .filter_map(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite());
        if let (Some(left), Some(right)) = (parts.next(), parts.next()) {
            window.left_width = left.clamp(COLUMN.0, COLUMN.1);
            window.right_width = right.clamp(COLUMN.0, COLUMN.1);
        }
    }
    let kept = keep::load_adjustments(&st.store);
    st.rotation = kept.rotation;
    st.mirror = kept.mirror;
    window.mode_index = match keep::load_mode(&st.store) {
        ColorMode::Color => 0,
        ColorMode::Gray => 1,
        ColorMode::BlackWhite => 2,
    };
    window.balance_index = match kept.balance {
        ColorBalance::None => 0,
        ColorBalance::Neutral => 1,
        ColorBalance::White => 2,
    };
    show_adjustments(window, &kept);
}

/// Writes the corrections of the Color section (but not the colour balance) in its boxes.
fn show_adjustments(window: &mut MainWindow, adjust: &Adjustments) {
    window.auto_levels = adjust.auto_levels;
    window.black_clip = adjust.black_clip as f32;
    window.white_clip = adjust.white_clip as f32;
    window.brightness = adjust.brightness;
    window.contrast = adjust.contrast;
    window.gamma = adjust.gamma as f32;
    window.threshold = i32::from(adjust.threshold);
    window.invert = adjust.invert;
}

/// The Reset colors button.
pub fn reset_colors(window: &mut MainWindow) {
    window.balance_index = 0;
    show_adjustments(window, &Adjustments::default());
    adjust_changed();
}

/// Puts the shown window where it was last closed, or at its preferred size, inside the
/// work area of the screen it was on (`ASAMALAR.md`: it opened bigger than a scaled screen).
pub fn place_window(window: &MainWindow, state: &SharedState) {
    let scale = f64::from(window.scale_factor).clamp(0.5, 8.0);
    let px = |logical: f64| (logical * scale).round() as i32;
    let saved = lock(state)
        .store
        .text(Setting::Geometry)
        .and_then(|t| Place::parse(&t));
    let screen = saved.and_then(placement::work_area_at);
    let Some(work) = screen.or_else(placement::work_area) else {
        return;
    };
    // the frame and title bar come on top of the size the window asks for
    let preferred = (px(PREFERRED.0 + 16.0), px(PREFERRED.1 + 40.0));
    placement::put_window(WINDOW_TITLE, placement::fit(saved, preferred, work));
}

/// A scan card was dropped `dy` pixels below its place: it moves among the scans of its group.
pub fn card_dropped(window: &mut MainWindow, state: &SharedState, index: usize, dy: f32) {
    let Some(CardKey::Scan(key)) = card_at(state, index) else {
        return;
    };
    let moved = {
        let mut st = lock(state);
        let siblings = st.session.siblings(key);
        let from = siblings.iter().position(|k| *k == key).unwrap_or(0);
        let steps = (dy / CARD_STEP_PX).round() as i64;
        let to = (from as i64 + steps).min(siblings.len() as i64 - 1).max(0);
        st.session.move_scan(key, to as usize)
    };
    if moved {
        say(window, "Moved: Save and Print follow the new order.");
    }
    refresh_session(window, state);
}

/// Tests: the demo bed as a full scan that has just come in.
#[cfg(test)]
pub fn demo_group(window: &mut MainWindow, state: &SharedState) {
    let mut settings = scan_settings(window, &lock(state));
    (settings.preview_dpi, settings.scan_dpi) = (100, 100);
    let kind = JobKind::Preview {
        full: true,
        settings,
    };
    lock(state).job_kind = Some(kind);
    let bed = lock(state).bed();
    let picture = scanplus_raster::render_sheet(bed, 100, 0, i64::MAX / 2);
    finish_scan(window, state, Ok(vec![picture]));
}
