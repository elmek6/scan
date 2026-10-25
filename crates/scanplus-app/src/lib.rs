//! The interface of Scan+. Only this crate knows Slint; everything below it is tested
//! without a window. `action`, `menu`, `toolbar` and `sections` hold the data behind the
//! menus and toolbars and are tested on their own; `store` holds the settings file and is
//! tested on its own too. This file (and `icons`) are the only places that touch the Slint
//! types generated from `ui/main.slint`.

pub mod action;
mod icons;
pub mod menu;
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

use std::rc::Rc;

use scanplus_core::model::{BackendKind, ColorMode, DeviceInfo, Source};
use scanplus_device::{Backend, DemoBackend};
use slint::{ComponentHandle, ModelRc, VecModel};

use action::{Action, Availability};
use icons::icon_image;
use sections::Part;
use store::Store;
use ui::{MainWindow, MenuSlot, ToolItem, ToolKind};

const FOLDER: &str = "Scan+";
const LOG_FILE: &str = "scanplus.log";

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

fn entry_of(action: Action) -> Entry {
    Entry {
        title: action.label().to_owned(),
        enabled: action.availability() == Availability::Ready,
        icon: action.icon(),
    }
}

fn menu_slots(window: &MainWindow, actions: &[Action]) -> ModelRc<MenuSlot> {
    let icons = window.global::<ui::Icons>();
    let slots: Vec<MenuSlot> = actions
        .iter()
        .map(|&action| {
            let entry = entry_of(action);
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

fn tool_items(window: &MainWindow, actions: &[Option<Action>]) -> ModelRc<ToolItem> {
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
                let entry = entry_of(*action);
                ToolItem {
                    kind: ToolKind::Button,
                    label: Default::default(),
                    tip: action.hover_tip().into(),
                    enabled: entry.enabled,
                    on: false,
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

/// Dispatches a ready command; a command that is not ready yet is reported to the log and
/// otherwise ignored (the interface greys it out, so reaching here at all means a slip).
fn dispatch(window: &MainWindow, action: Action) {
    if action.availability() != Availability::Ready {
        log_line(&format!("yoksayildi (henuz hazir degil): {action:?}"));
        return;
    }
    match action {
        Action::Exit => {
            let _ = window.hide();
        }
        Action::FindScanners => refresh_devices(window),
        other => log_line(&format!("hazir ama islenmedi: {other:?}")),
    }
}

fn device_label(info: &DeviceInfo) -> String {
    if info.backend == BackendKind::Demo {
        info.name.clone()
    } else {
        format!("{} ({})", info.name, info.backend.label())
    }
}

fn refresh_devices(window: &MainWindow) {
    let found: Vec<DeviceInfo> = backends(true).iter().flat_map(|b| b.devices()).collect();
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
}

/// Opens the main window and runs until it is closed. `demo_only` is `--demo` on the command
/// line.
pub fn run(demo_only: bool) -> Result<(), slint::PlatformError> {
    log_line(&format!("Scan+ baslatiliyor (--demo: {demo_only})"));
    let window = MainWindow::new()?;
    let store = Rc::new(std::cell::RefCell::new(Store::open()));

    // ------------------------------------------------------------------ menus
    window.set_file_items_a(menu_slots(&window, menu::FILE_A));
    window.set_file_items_b(menu_slots(&window, menu::FILE_B));
    window.set_edit_items_a(menu_slots(&window, menu::EDIT_A));
    window.set_edit_items_b(menu_slots(&window, menu::EDIT_B));
    window.set_scan_items_a(menu_slots(&window, menu::SCAN_A));
    window.set_scan_items_b(menu_slots(&window, menu::SCAN_B));
    window.set_view_items_a(menu_slots(&window, menu::VIEW_A));
    window.set_help_items_a(menu_slots(&window, menu::HELP_A));

    {
        let window_weak = window.as_weak();
        window.on_file_command(move |index| {
            run_command(
                &window_weak,
                concat(menu::FILE_A, menu::FILE_B)
                    .get(index as usize)
                    .copied(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        window.on_edit_command(move |index| {
            run_command(
                &window_weak,
                concat(menu::EDIT_A, menu::EDIT_B)
                    .get(index as usize)
                    .copied(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        window.on_scan_command(move |index| {
            run_command(
                &window_weak,
                concat(menu::SCAN_A, menu::SCAN_B)
                    .get(index as usize)
                    .copied(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        window.on_view_command(move |index| {
            run_command(&window_weak, menu::VIEW_A.get(index as usize).copied());
        });
    }
    {
        let window_weak = window.as_weak();
        window.on_help_command(move |index| {
            run_command(&window_weak, menu::HELP_A.get(index as usize).copied());
        });
    }

    // ---------------------------------------------------------------- toolbars
    window.set_tools(tool_items(&window, toolbar::MAIN_TOOLBAR));
    window.set_panel_tools(tool_items(&window, toolbar::PANEL_TOP));
    window.set_bottom_tools(tool_items(&window, toolbar::PANEL_BOTTOM));
    {
        let window_weak = window.as_weak();
        window.on_tool_picked(move |index| {
            run_command(
                &window_weak,
                toolbar::MAIN_TOOLBAR.get(index as usize).copied().flatten(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        window.on_panel_tool_picked(move |index| {
            run_command(
                &window_weak,
                toolbar::PANEL_TOP.get(index as usize).copied().flatten(),
            );
        });
    }
    {
        let window_weak = window.as_weak();
        window.on_bottom_tool_picked(move |index| {
            run_command(
                &window_weak,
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
    refresh_devices(&window);
    {
        let window_weak = window.as_weak();
        window.on_refresh_devices(move || {
            if let Some(window) = window_weak.upgrade() {
                refresh_devices(&window);
            }
        });
    }

    // ------------------------------------------------------------------ sections
    {
        let opened: Vec<Part> = store
            .borrow()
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
    window.set_crop_x("0.0".into());
    window.set_crop_y("0.0".into());
    window.set_crop_w("0.0".into());
    window.set_crop_h("0.0".into());
    window.set_balance_items(ModelRc::new(VecModel::from(vec![
        "None".into(),
        "Neutral".into(),
        "White balance".into(),
    ])));
    window.set_gamma(1.0);
    window.set_threshold(128);

    // -------------------------------------------------------------- prescan bar
    window.set_prescan_label("Prescan".into());
    window.set_prescan_tip(Action::Prescan.hover_tip().into());
    window.set_prescan_enabled(false);
    window.set_prescan_menu_enabled(false);
    window.on_prescan_clicked(|| log_line("yoksayildi (henuz hazir degil): Prescan"));
    window.on_prescan_menu_clicked(|| log_line("yoksayildi (henuz hazir degil): prescan menu"));

    // ---------------------------------------------------------------- session panel
    window.set_group_enabled(false);
    window.set_zoom_text("\u{2014}".into());

    // left/right column widths, taken over from the splitter setting if there is one
    if let Some(sizes) = store.borrow().text(scanplus_settings::Setting::Splitter3) {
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
        let store = Rc::clone(&store);
        let window_weak = window.as_weak();
        move || {
            if let Some(window) = window_weak.upgrade() {
                let mut store = store.borrow_mut();
                store.put_text(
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
                store.put_list(scanplus_settings::Setting::OpenSections, opened);
            }
            slint::CloseRequestResponse::HideWindow
        }
    });

    window.run()
}

/// Two action lists as one, for turning a menu index back into the action it names.
fn concat(a: &'static [Action], b: &'static [Action]) -> Vec<Action> {
    a.iter().chain(b.iter()).copied().collect()
}

/// Dispatches `action` on the window behind `window_weak`, if both are still there.
fn run_command(window_weak: &slint::Weak<MainWindow>, action: Option<Action>) {
    let (Some(window), Some(action)) = (window_weak.upgrade(), action) else {
        return;
    };
    dispatch(&window, action);
}
