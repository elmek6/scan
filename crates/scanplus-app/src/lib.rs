//! The interface of Scan+. Only this crate knows Slint; everything below it is tested
//! without a window. `action`, `menu`, `toolbar`, `sections` and `scan` hold the data behind
//! the menus and toolbars and are tested on their own; `scanjob` runs a scan off the UI thread;
//! `store` holds the settings file and is tested on its own too. This file (and `icons` and
//! `render`) are the only places that touch the Slint types generated from `ui/main.slint`.

pub mod action;
mod icons;
pub mod menu;
mod render;
pub mod scan;
mod scanjob;
pub mod sections;
pub mod store;
pub mod toolbar;

// the code Slint writes from `ui/main.slint` is not ours: the no-panic check of `Derle.bat` is
// for the code written by hand
#[allow(
    missing_docs,
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::print_stdout,
    clippy::dbg_macro,
    unused,
    dead_code
)]
mod ui {
    slint::include_modules!();
}

use std::sync::{Arc, Mutex};

use scanplus_core::model::{
    BackendKind, Capabilities, ColorMode, DeviceInfo, Rect, ScanRequest, Source,
};
use scanplus_device::{Backend, DemoBackend, ScanError, ScanProgress, Scanner};
use scanplus_raster::Picture;
use scanplus_settings::Setting;
use slint::{ComponentHandle, ModelRc, VecModel};

use action::{Action, Availability};
use icons::icon_image;
use scan::{DpiMenuLine, PrescanMode};
use scanjob::ScanJob;
use sections::{CropSize, Part};
use store::Store;
use ui::{MainWindow, MenuSlot, ToolItem, ToolKind};

const FOLDER: &str = "Scan+";
const LOG_FILE: &str = "scanplus.log";
/// The bed used before any scanner has been opened (A4-ish, ScanIt's own fallback).
const FALLBACK_BED: (f64, f64) = (216.0, 297.0);

/// Writes one line to `%LOCALAPPDATA%\Scan+\scanplus.log`, creating the folder if needed.
/// A log that cannot be written is not a reason to stop the program.
fn log_line(text: &str) {
    let Some(base) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let folder = std::path::PathBuf::from(base).join(FOLDER);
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

/// Which drag tool the view responds to (`AGENTS.md`/B2: Select draws the crop box; a scan to
/// drag with Hold does not exist before B3, so it is only a mode marker for now).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Hold,
}

/// Everything about the running session that is not Slint: the settings store, the opened
/// scanner's capabilities, the crop box, the scan in progress (if any) and the view's state.
struct AppState {
    store: Store,
    capabilities: Option<Capabilities>,
    device_info: Option<DeviceInfo>,
    crop: Rect,
    mode: PrescanMode,
    job: Option<ScanJob>,
    tool: Tool,
    /// The last scan or prescan, at its own resolution; kept (not just its thumbnail) so
    /// `find_originals` can look at its real pixels.
    preview: Option<Picture>,
}

impl AppState {
    fn bed(&self) -> Rect {
        self.capabilities.as_ref().map_or_else(
            || Rect::new(0.0, 0.0, FALLBACK_BED.0, FALLBACK_BED.1),
            Capabilities::bed,
        )
    }
}

type SharedState = Arc<Mutex<AppState>>;

/// Locks the session state; a poisoned lock (a previous access panicked, which `Derle.bat`'s
/// no-panic check should already have ruled out) still gives access to the state rather than
/// panicking itself (`AGENTS.md`: never crash).
fn lock(state: &SharedState) -> std::sync::MutexGuard<'_, AppState> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `--demo` forces the demo backend; today it is the only backend there is (`ASAMALAR.md` >
/// Açık kalemler: USB/WIA are not written yet), so this flag changes nothing visible yet but
/// is accepted and recorded, as the stages that add real backends will need it.
fn backends(demo_only: bool) -> Vec<Box<dyn Backend>> {
    let _ = demo_only;
    vec![Box::new(DemoBackend)]
}

/// A plain-data menu entry built from an [`Action`]: title, whether it works, and the icon
/// name. Kept apart from [`ui::MenuSlot`] so the mapping from `Action` to a menu line can be
/// read without the Slint types.
struct Entry {
    title: String,
    enabled: bool,
    icon: Option<&'static str>,
}

/// An action's static entry, further gated by `ready` (whether it can actually run now, e.g.
/// Abort only while a scan runs): a command the interface has not reached yet is never
/// enabled by `ready` alone.
fn entry_of(action: Action, ready: bool) -> Entry {
    Entry {
        title: action.label().to_owned(),
        enabled: action.availability() == Availability::Ready && ready,
        icon: action.icon(),
    }
}

fn menu_slots(window: &MainWindow, actions: &[Action], state: &AppState) -> ModelRc<MenuSlot> {
    let icons = window.global::<ui::Icons>();
    let slots: Vec<MenuSlot> = actions
        .iter()
        .map(|&action| {
            let entry = entry_of(action, runtime_ready(action, state));
            MenuSlot {
                title: entry.title.into(),
                enabled: entry.enabled,
                icon: entry
                    .icon
                    .map(|name| icon_image(&icons, name))
                    .unwrap_or_default(),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(slots))
}

fn tool_items(
    window: &MainWindow,
    actions: &[Option<Action>],
    state: &AppState,
    active: Option<Action>,
) -> ModelRc<ToolItem> {
    let icons = window.global::<ui::Icons>();
    let items: Vec<ToolItem> = actions
        .iter()
        .map(|slot| match slot {
            None => ToolItem {
                kind: ToolKind::Separator,
                label: Default::default(),
                tip: Default::default(),
                enabled: false,
                on: false,
                icon: Default::default(),
            },
            Some(action) => {
                let entry = entry_of(*action, runtime_ready(*action, state));
                ToolItem {
                    kind: ToolKind::Button,
                    label: Default::default(),
                    tip: action.hover_tip().into(),
                    enabled: entry.enabled,
                    on: Some(*action) == active,
                    icon: entry
                        .icon
                        .map(|name| icon_image(&icons, name))
                        .unwrap_or_default(),
                }
            }
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

/// Whether a B2 command can actually run right now, on top of its static availability
/// (ScanIt's own `update_buttons`): most of the scan menu needs a capability or an idle
/// scanner, `Abort` needs the opposite.
fn runtime_ready(action: Action, state: &AppState) -> bool {
    let busy = state.job.is_some();
    match action {
        Action::Prescan => state.capabilities.is_some() && !busy,
        Action::Abort => busy,
        Action::FindOriginals => state.capabilities.is_some() && !busy,
        Action::WholeBed => state.capabilities.is_some() && !busy,
        Action::FitToWindow | Action::ActualSize => state.capabilities.is_some(),
        Action::FindScanners => !busy,
        _ => true,
    }
}

/// Dispatches a ready command; a command that is not ready yet is reported to the log and
/// otherwise ignored (the interface greys it out, so reaching here at all means a slip).
fn dispatch(window: &MainWindow, action: Action, state: &SharedState) {
    let ok = action.availability() == Availability::Ready && runtime_ready(action, &lock(state));
    if !ok {
        log_line(&format!(
            "yoksayildi (henuz hazir degil veya mesgul): {action:?}"
        ));
        return;
    }
    match action {
        Action::Exit => {
            let _ = window.hide();
        }
        Action::FindScanners => refresh_devices(window, state),
        Action::Prescan => start_or_abort(window, state),
        Action::Abort => {
            if let Some(job) = &lock(state).job {
                job.cancel();
            }
        }
        Action::FindOriginals => find_originals(window, state),
        Action::WholeBed => {
            let bed = lock(state).bed();
            lock(state).crop = bed;
            set_crop_fields(window, state);
        }
        Action::FitToWindow => {
            window.set_zoom_actual(false);
            update_zoom_text(window);
        }
        Action::ActualSize => {
            window.set_zoom_actual(true);
            update_zoom_text(window);
        }
        Action::ShowCoordinateRulers => {
            window.set_show_rulers(!window.get_show_rulers());
        }
        Action::SelectTool => set_tool(window, state, Tool::Select),
        Action::HoldTool => set_tool(window, state, Tool::Hold),
        other => log_line(&format!("hazir ama islenmedi: {other:?}")),
    }
    refresh_commands(window, state);
}

fn set_tool(window: &MainWindow, state: &SharedState, tool: Tool) {
    lock(state).tool = tool;
    let draggable = tool == Tool::Select && window.get_has_image();
    window.set_crop_draggable(draggable);
}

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

/// Opens the `index`-th device of [`all_devices`], if there is one (a fresh backend list each
/// time: today's backends hold no state of their own, so this is as good as keeping one open).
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

fn refresh_devices(window: &MainWindow, state: &SharedState) {
    let found: Vec<DeviceInfo> = all_devices(true);
    let labels: Vec<slint::SharedString> = if found.is_empty() {
        vec!["No scanner found".into()]
    } else {
        found.iter().map(|info| device_label(info).into()).collect()
    };
    window.set_device_items(ModelRc::new(VecModel::from(labels)));
    window.set_device_index(0);
    window.set_device_trouble(found.is_empty());
    window.set_device_note(if found.is_empty() {
        "No scanner found.".into()
    } else {
        "".into()
    });
    refresh_capabilities(window, state);
}

/// Opens the selected device just to read its capabilities (bed size, resolutions, modes),
/// then closes it again; the crop box resets to the whole bed, as ScanIt does when the device
/// changes.
fn refresh_capabilities(window: &MainWindow, state: &SharedState) {
    let index = window.get_device_index().max(0) as usize;
    match open_nth_device(true, index) {
        Some((info, Ok(mut scanner))) => {
            let caps = scanner.capabilities().clone();
            scanner.close();
            let bed = caps.bed();
            let mut st = lock(state);
            st.mode = st.mode.snapped(&caps.resolutions);
            st.crop = bed;
            st.device_info = Some(info);
            st.capabilities = Some(caps);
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
    refresh_commands(window, state);
}

fn update_bed(window: &MainWindow, state: &SharedState) {
    let bed = lock(state).bed();
    window.set_bed_w(bed.w as f32);
    window.set_bed_h(bed.h as f32);
    window.set_ruler_ticks_x(ModelRc::new(VecModel::from(scan::ruler_ticks(bed.w))));
    window.set_ruler_ticks_y(ModelRc::new(VecModel::from(scan::ruler_ticks(bed.h))));
}

fn set_crop_fields(window: &MainWindow, state: &SharedState) {
    let crop = lock(state).crop;
    window.set_crop_x(format!("{:.1}", crop.x).into());
    window.set_crop_y(format!("{:.1}", crop.y).into());
    window.set_crop_w(format!("{:.1}", crop.w).into());
    window.set_crop_h(format!("{:.1}", crop.h).into());
    window.set_crop_x_mm(crop.x as f32);
    window.set_crop_y_mm(crop.y as f32);
    window.set_crop_w_mm(crop.w as f32);
    window.set_crop_h_mm(crop.h as f32);
}

/// The Prescan bar's text, tip and enabled state (ScanIt's own `update_buttons`): the button
/// doubles as Abort while a scan runs.
fn update_prescan_bar(window: &MainWindow, state: &SharedState) {
    let st = lock(state);
    let busy = st.job.is_some();
    let ready = st.capabilities.is_some() && !busy;
    window.set_prescan_label(if busy {
        "Abort".into()
    } else {
        st.mode.button_label().into()
    });
    window.set_prescan_enabled(ready || busy);
    window.set_prescan_menu_enabled(!busy && st.capabilities.is_some());
    window.set_prescan_tip(
        if busy {
            "Stop the running prescan or scan; the part already scanned is kept.".to_owned()
        } else if st.mode.is_full() {
            format!(
                "Scan the whole bed at {} dpi; draw the crop box, then press Scan Crop Box",
                st.mode.dpi()
            )
        } else {
            format!(
                "Prescan the whole bed at {} dpi; draw the crop box, then press Scan Crop Box to scan it again",
                st.mode.dpi()
            )
        }
        .into(),
    );
}

fn update_dpi_menu(window: &MainWindow, state: &SharedState) {
    let st = lock(state);
    let Some(caps) = &st.capabilities else {
        window.set_prescan_menu_items(ModelRc::new(VecModel::from(Vec::<ui::DpiMenuLine>::new())));
        return;
    };
    let lines = scan::dpi_menu_lines(&caps.resolutions, st.mode);
    let items: Vec<ui::DpiMenuLine> = lines
        .iter()
        .map(|line| match *line {
            DpiMenuLine::Header(full) => ui::DpiMenuLine {
                title: (if full { "Full scan" } else { "Preview + scan" }).into(),
                enabled: false,
                bold: full,
                checked: false,
            },
            DpiMenuLine::Choice(mode, current) => ui::DpiMenuLine {
                title: format!(
                    "{} {} dpi",
                    if mode.is_full() { "Scan" } else { "Prescan" },
                    mode.dpi()
                )
                .into(),
                enabled: true,
                bold: mode.is_full(),
                checked: current,
            },
        })
        .collect();
    window.set_prescan_menu_items(ModelRc::new(VecModel::from(items)));
}

fn update_zoom_text(window: &MainWindow) {
    window.set_zoom_text(if !window.get_has_image() {
        "\u{2014}".into()
    } else if window.get_zoom_actual() {
        "Zoom 100 %".into()
    } else {
        "Zoom: Fit".into()
    });
}

/// Re-reads every menu, toolbar and prescan-bar property that depends on runtime state
/// (busy/idle, a capability known or not): called after anything that can change them.
fn refresh_commands(window: &MainWindow, state: &SharedState) {
    let st = lock(state);
    window.set_scan_items_a(menu_slots(window, menu::SCAN_A, &st));
    window.set_scan_items_b(menu_slots(window, menu::SCAN_B, &st));
    window.set_view_items_a(menu_slots(window, menu::VIEW_A, &st));
    let active = match st.tool {
        Tool::Select => Some(Action::SelectTool),
        Tool::Hold => Some(Action::HoldTool),
    };
    window.set_tools(tool_items(window, toolbar::MAIN_TOOLBAR, &st, active));
    drop(st);
    update_prescan_bar(window, state);
}

fn selected_color_mode(window: &MainWindow) -> ColorMode {
    match window.get_mode_index() {
        1 => ColorMode::Gray,
        2 => ColorMode::BlackWhite,
        _ => ColorMode::Color,
    }
}

/// The Prescan bar's button: starts a scan, or (while one runs) cancels it (ScanIt's own
/// `start_preview`/`abort`).
fn start_or_abort(window: &MainWindow, state: &SharedState) {
    if lock(state).job.is_some() {
        if let Some(job) = &lock(state).job {
            job.cancel();
        }
        return;
    }
    let (mode, device_index) = {
        let st = lock(state);
        if st.capabilities.is_none() {
            return;
        }
        (st.mode, window.get_device_index())
    };
    let Some((_, Ok(scanner))) = open_nth_device(true, device_index.max(0) as usize) else {
        log_line("scanner could not be opened for scanning");
        return;
    };
    let request = ScanRequest {
        dpi: mode.dpi(),
        mode: selected_color_mode(window),
        source: Source::Flatbed,
        area: None,
    };

    let progress_window = window.as_weak();
    let on_progress = move |p: ScanProgress| {
        let progress_window = progress_window.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(window) = progress_window.upgrade() else {
                return;
            };
            window.set_progress_visible(true);
            window.set_progress_fraction(p.fraction as f32);
            let (w, h) =
                render::thumbnail_size(p.partial.width, p.total_lines.max(p.partial.height));
            window.set_view_image(render::live_thumbnail(&p.partial, p.total_lines));
            window.set_has_image(true);
            window.set_picture_w(w as f32);
            window.set_picture_h(h as f32);
            update_zoom_text(&window);
        });
    };

    let done_window = window.as_weak();
    let done_state = Arc::clone(state);
    let on_done = move |result: Result<Vec<Picture>, ScanError>| {
        let done_window = done_window.clone();
        let done_state = Arc::clone(&done_state);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(window) = done_window.upgrade() else {
                return;
            };
            finish_scan(&window, &done_state, result);
        });
    };

    let job = ScanJob::start(scanner, request, on_progress, on_done);
    lock(state).job = Some(job);
    window.set_progress_visible(true);
    window.set_progress_fraction(0.0);
    refresh_commands(window, state);
}

/// A scan has finished, been cancelled with nothing in yet, or failed (ScanIt's own
/// `on_scanned`): shows what came in, if anything, and resets the crop box to the whole bed
/// ready to be drawn again.
fn finish_scan(window: &MainWindow, state: &SharedState, result: Result<Vec<Picture>, ScanError>) {
    let stopped = lock(state).job.as_ref().is_some_and(ScanJob::is_cancelled);
    lock(state).job = None;
    window.set_progress_visible(false);
    match result {
        Ok(images) => {
            if let Some(picture) = images.into_iter().next() {
                let note = if stopped {
                    " (stopped: only the part scanned so far)"
                } else {
                    ""
                };
                log_line(&format!(
                    "scan done: {} x {} px{note}",
                    picture.width, picture.height
                ));
                window.set_size_text(
                    scan::size_text(picture.width, picture.height, picture.channels()).into(),
                );
                let (w, h) = render::thumbnail_size(picture.width, picture.height);
                window.set_view_image(render::thumbnail(&picture));
                window.set_has_image(true);
                window.set_picture_w(w as f32);
                window.set_picture_h(h as f32);
                let bed = lock(state).bed();
                let mut st = lock(state);
                st.crop = bed;
                st.preview = Some(picture);
            }
        }
        Err(ScanError::Cancelled) => {
            // nothing came in at all: whatever was shown before (if anything) stays
        }
        Err(ScanError::Failed(message)) => {
            log_line(&format!("scan failed: {message}"));
        }
    }
    set_crop_fields(window, state);
    update_zoom_text(window);
    let tool = lock(state).tool;
    set_tool(window, state, tool);
    refresh_commands(window, state);
}

/// Finds the originals on the bed from the last prescan/scan and draws the crop box around
/// them (ScanIt's own `auto_crop_now`); says so when there is no prescan yet, or the bed looks
/// empty.
fn find_originals(window: &MainWindow, state: &SharedState) {
    let (picture_dpi, bed) = {
        let st = lock(state);
        (st.mode.dpi(), st.bed())
    };
    let Some(area) = lock(state)
        .preview
        .as_ref()
        .and_then(|picture| scanplus_raster::auto_crop(picture, f64::from(picture_dpi), 24, 2.0))
    else {
        log_line("find originals: no prescan yet, or the bed looks empty");
        return;
    };
    lock(state).crop = area.clamped(bed.w, bed.h);
    set_crop_fields(window, state);
}

/// Opens the main window and runs until it is closed. `demo_only` is `--demo` on the command
/// line.
pub fn run(demo_only: bool) -> Result<(), slint::PlatformError> {
    log_line(&format!("Scan+ baslatiliyor (--demo: {demo_only})"));
    let window = MainWindow::new()?;
    let store = Store::open();
    let state: SharedState = Arc::new(Mutex::new(AppState {
        store,
        capabilities: None,
        device_info: None,
        crop: Rect::new(0.0, 0.0, FALLBACK_BED.0, FALLBACK_BED.1),
        mode: PrescanMode::Full(state_full_scan_default()),
        job: None,
        tool: Tool::Select,
        preview: None,
    }));
    {
        let mut st = lock(&state);
        let full = st.store.flag(Setting::FullScan, true);
        let dpi = if full {
            st.store.int(Setting::ScanResolution, 300)
        } else {
            st.store.int(Setting::PreviewResolution, 75)
        }
        .max(1) as u32;
        st.mode = if full {
            PrescanMode::Full(dpi)
        } else {
            PrescanMode::Preview(dpi)
        };
    }

    // ------------------------------------------------------------------ menus
    window.set_file_items_a(menu_slots(&window, menu::FILE_A, &lock(&state)));
    window.set_file_items_b(menu_slots(&window, menu::FILE_B, &lock(&state)));
    window.set_edit_items_a(menu_slots(&window, menu::EDIT_A, &lock(&state)));
    window.set_edit_items_b(menu_slots(&window, menu::EDIT_B, &lock(&state)));
    window.set_scan_items_a(menu_slots(&window, menu::SCAN_A, &lock(&state)));
    window.set_scan_items_b(menu_slots(&window, menu::SCAN_B, &lock(&state)));
    window.set_view_items_a(menu_slots(&window, menu::VIEW_A, &lock(&state)));
    window.set_help_items_a(menu_slots(&window, menu::HELP_A, &lock(&state)));

    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_file_command(move |index| {
            run_command(
                &window_weak,
                &state,
                concat(menu::FILE_A, menu::FILE_B)
                    .get(index as usize)
                    .copied(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_edit_command(move |index| {
            run_command(
                &window_weak,
                &state,
                concat(menu::EDIT_A, menu::EDIT_B)
                    .get(index as usize)
                    .copied(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_scan_command(move |index| {
            run_command(
                &window_weak,
                &state,
                concat(menu::SCAN_A, menu::SCAN_B)
                    .get(index as usize)
                    .copied(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_view_command(move |index| {
            run_command(
                &window_weak,
                &state,
                menu::VIEW_A.get(index as usize).copied(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_help_command(move |index| {
            run_command(
                &window_weak,
                &state,
                menu::HELP_A.get(index as usize).copied(),
            );
        });
    }

    // ---------------------------------------------------------------- toolbars
    window.set_panel_tools(tool_items(&window, toolbar::PANEL_TOP, &lock(&state), None));
    window.set_bottom_tools(tool_items(
        &window,
        toolbar::PANEL_BOTTOM,
        &lock(&state),
        None,
    ));
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_tool_picked(move |index| {
            run_command(
                &window_weak,
                &state,
                toolbar::MAIN_TOOLBAR.get(index as usize).copied().flatten(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_panel_tool_picked(move |index| {
            run_command(
                &window_weak,
                &state,
                toolbar::PANEL_TOP.get(index as usize).copied().flatten(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_bottom_tool_picked(move |index| {
            run_command(
                &window_weak,
                &state,
                toolbar::PANEL_BOTTOM.get(index as usize).copied().flatten(),
            );
        });
    }

    // ------------------------------------------------------------------ input
    window.set_mode_items(ModelRc::new(VecModel::from(
        [ColorMode::Color, ColorMode::Gray, ColorMode::BlackWhite]
            .map(|m| slint::SharedString::from(m.label()))
            .to_vec(),
    )));
    window.set_source_items(ModelRc::new(VecModel::from(vec![
        slint::SharedString::from(Source::Flatbed.label()),
    ])));
    window.set_source_visible(false);
    refresh_devices(&window, &state);
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_refresh_devices(move || {
            if let Some(window) = window_weak.upgrade() {
                refresh_devices(&window, &state);
            }
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_device_chosen(move || {
            if let Some(window) = window_weak.upgrade() {
                refresh_capabilities(&window, &state);
            }
        });
    }

    // ------------------------------------------------------------------ sections
    {
        let opened: Vec<Part> = lock(&state)
            .store
            .list(scanplus_settings::Setting::OpenSections)
            .iter()
            .filter_map(|s| Part::parse(s))
            .collect();
        window.set_filter_opened(opened.contains(&Part::Filter));
        window.set_crop_opened(opened.contains(&Part::Crop));
        window.set_color_opened(opened.contains(&Part::Color));
    }
    window.set_sharpen_items(ModelRc::new(VecModel::from(vec![
        "None".into(),
        "Light".into(),
        "Strong".into(),
    ])));
    window.set_crop_size_items(ModelRc::new(VecModel::from(
        sections::CropSize::ALL
            .iter()
            .map(|c| slint::SharedString::from(c.label()))
            .collect::<Vec<_>>(),
    )));
    set_crop_fields(&window, &state);
    window.set_balance_items(ModelRc::new(VecModel::from(vec![
        "None".into(),
        "Neutral".into(),
        "White balance".into(),
    ])));
    window.set_gamma(1.0);
    window.set_threshold(128);
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_crop_typed(move || {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let bed = lock(&state).bed();
            let parse = |s: slint::SharedString| s.parse::<f64>().unwrap_or(0.0);
            let rect = Rect::new(
                parse(window.get_crop_x()),
                parse(window.get_crop_y()),
                parse(window.get_crop_w()),
                parse(window.get_crop_h()),
            )
            .clamped(bed.w, bed.h);
            lock(&state).crop = rect;
            set_crop_fields(&window, &state);
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_crop_dragged(move |x_mm, y_mm, w_mm, h_mm| {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let bed = lock(&state).bed();
            let rect = Rect::new(
                f64::from(x_mm),
                f64::from(y_mm),
                f64::from(w_mm),
                f64::from(h_mm),
            )
            .clamped(bed.w, bed.h);
            lock(&state).crop = rect;
            set_crop_fields(&window, &state);
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_whole_bed(move || {
            if let Some(window) = window_weak.upgrade() {
                dispatch(&window, Action::WholeBed, &state);
            }
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_find_originals(move || {
            if let Some(window) = window_weak.upgrade() {
                dispatch(&window, Action::FindOriginals, &state);
            }
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_crop_size_chosen(move || {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let Some(size) = CropSize::ALL.get(window.get_crop_size_index().max(0) as usize) else {
                return;
            };
            match size {
                CropSize::WholeBed => dispatch(&window, Action::WholeBed, &state),
                CropSize::Auto => dispatch(&window, Action::FindOriginals, &state),
                CropSize::Manual => {}
                other => {
                    if let Some(size_mm) = other.size_mm() {
                        let bed = lock(&state).bed();
                        lock(&state).crop = scan::centered(size_mm, bed.w, bed.h);
                        set_crop_fields(&window, &state);
                    }
                }
            }
        });
    }

    // -------------------------------------------------------------- prescan bar
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_prescan_clicked(move || {
            if let Some(window) = window_weak.upgrade() {
                start_or_abort(&window, &state);
            }
        });
    }
    {
        let window_weak = window.as_weak();
        let state = Arc::clone(&state);
        window.on_prescan_dpi_picked(move |index| {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let picked = {
                let st = lock(&state);
                st.capabilities.as_ref().and_then(|caps| {
                    scan::dpi_menu_lines(&caps.resolutions, st.mode)
                        .get(index as usize)
                        .copied()
                })
            };
            if let Some(DpiMenuLine::Choice(mode, _)) = picked {
                {
                    let mut st = lock(&state);
                    st.mode = mode;
                    st.store.put_flag(Setting::FullScan, mode.is_full());
                    if mode.is_full() {
                        st.store
                            .put_text(Setting::ScanResolution, &mode.dpi().to_string());
                    } else {
                        st.store
                            .put_text(Setting::PreviewResolution, &mode.dpi().to_string());
                    }
                }
                update_dpi_menu(&window, &state);
                refresh_commands(&window, &state);
            }
        });
    }

    // ---------------------------------------------------------------- session panel
    window.set_group_enabled(false);
    window.set_has_image(false);
    window.set_zoom_actual(false);
    window.set_show_rulers(false);
    update_zoom_text(&window);
    update_bed(&window, &state);
    refresh_commands(&window, &state);

    // left/right column widths, taken over from the splitter setting if there is one
    if let Some(sizes) = lock(&state)
        .store
        .text(scanplus_settings::Setting::Splitter3)
    {
        let mut parts = sizes.split(',');
        if let (Some(left), Some(right)) = (
            parts.next().and_then(|v| v.trim().parse::<f32>().ok()),
            parts.next().and_then(|v| v.trim().parse::<f32>().ok()),
        ) {
            window.set_left_width(left);
            window.set_right_width(right);
        }
    }

    window.window().on_close_requested({
        let state = Arc::clone(&state);
        let window_weak = window.as_weak();
        move || {
            if let Some(window) = window_weak.upgrade() {
                if let Some(job) = &lock(&state).job {
                    job.cancel();
                }
                let mut st = lock(&state);
                st.store.put_text(
                    scanplus_settings::Setting::Splitter3,
                    &format!("{},{}", window.get_left_width(), window.get_right_width()),
                );
                let mut opened = Vec::new();
                if window.get_filter_opened() {
                    opened.push(Part::Filter.stored_name().to_owned());
                }
                if window.get_crop_opened() {
                    opened.push(Part::Crop.stored_name().to_owned());
                }
                if window.get_color_opened() {
                    opened.push(Part::Color.stored_name().to_owned());
                }
                st.store
                    .put_list(scanplus_settings::Setting::OpenSections, opened);
            }
            slint::CloseRequestResponse::HideWindow
        }
    });

    window.run()
}

/// The `FullScan` default read before the store is open, for [`AppState`]'s placeholder
/// (overwritten right after from the store, ScanIt's own fallback of `True, 300`).
fn state_full_scan_default() -> u32 {
    300
}

/// Two action lists as one, for turning a menu index back into the action it names.
fn concat(a: &'static [Action], b: &'static [Action]) -> Vec<Action> {
    a.iter().chain(b.iter()).copied().collect()
}

/// Dispatches `action` on the window behind `window_weak`, if both are still there.
fn run_command(window_weak: &slint::Weak<MainWindow>, state: &SharedState, action: Option<Action>) {
    let (Some(window), Some(action)) = (window_weak.upgrade(), action) else {
        return;
    };
    dispatch(&window, action, state);
}
