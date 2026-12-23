//! What each [`Message`] of the person does: it writes the control's own new value into the
//! window, then calls the logic of `desk`. No window is needed to test it.

use scanplus_core::model::Rect;
use scanplus_settings::Setting;

use crate::action::Action;
use crate::cropbox::{self, CropDrag};
use crate::desk::{self, COLUMN, SharedState, lock};
use crate::keymap::{Key, Mods, Named};
use crate::menu;
use crate::printjob::{ScaleChoice, parse_percent};
use crate::scan::{self, DpiMenuLine};
use crate::sections::{CropSize, Part};
use crate::session::CardKey;
use crate::toolbar;
use crate::widgets::{TOOL, TOOL_ARROW, TOOL_LINE};
use crate::window::{
    CropField, Drag, MainWindow, Message, MouseButton, PaneEvent, Popup, PrintNumber, SpinId,
    Splitter,
};

/// How near an edge of the crop box counts as on it, in pixels.
const NEAR: f32 = 7.0;
/// How far a card is dragged before it is not a click any more.
const CARD_SLACK: f32 = 6.0;
/// How near the card list's top or bottom a dragged card scrolls it.
const EDGE: f32 = 30.0;
/// The bar between two columns.
pub const SPLITTER: f32 = 5.0;
/// The menu bar and the toolbar above the middle view.
pub const MENU_BAR: f32 = 28.0;
/// See [`MENU_BAR`].
pub const TOOLBAR: f32 = 34.0;
/// The status bar.
pub const STATUS: f32 = 28.0;
/// The Prescan bar.
pub const PRESCAN_BAR: f32 = 44.0;
/// The room round the middle view.
pub const PANE_MARGIN: f32 = 8.0;

/// Where the mouse was last seen in the window.
static MOUSE: std::sync::Mutex<(f32, f32)> = std::sync::Mutex::new((0.0, 0.0));

/// Remembers where the mouse is, for menus that open at it.
pub fn note_mouse(x: f32, y: f32) {
    if let Ok(mut at) = MOUSE.lock() {
        *at = (x, y);
    }
}

/// Where the mouse was last seen.
fn mouse() -> (f32, f32) {
    MOUSE.lock().map(|at| *at).unwrap_or_default()
}

/// Does what `message` asks for.
pub fn handle(window: &mut MainWindow, state: &SharedState, message: Message) {
    // a whole-number box shows what was typed only while it is typed in
    if !matches!(
        message,
        Message::SpinTyped(..)
            | Message::Wake
            | Message::Ants
            | Message::MouseMoved(..)
            | Message::Modifiers(_)
            | Message::Pane(PaneEvent::Moved(..) | PaneEvent::Resized(..))
    ) {
        window.typing = None;
    }
    match message {
        Message::Nothing => {}
        Message::Command(action) => {
            window.popup = None;
            desk::dispatch(window, action, state);
        }
        Message::Wake => {
            for job in crate::later::take() {
                job(window, state);
            }
        }

        Message::BarPressed(at) => {
            let open = window.popup == Some(Popup::Bar(at));
            close_popup(window, state);
            window.popup = (!open).then_some(Popup::Bar(at));
        }
        Message::BarHovered(at) => {
            if matches!(window.popup, Some(Popup::Bar(open)) if open != at) {
                window.popup = Some(Popup::Bar(at));
                window.popup_line = None;
            }
        }
        Message::OpenPopup(popup) => open_popup(window, popup),
        Message::ToolMenu(action) => {
            let at = (
                window.left_width + SPLITTER + tool_left(action),
                MENU_BAR + (TOOLBAR + TOOL) / 2.0,
            );
            desk::tool_menu(window, state, action, at);
        }
        Message::PopupPicked(line) => popup_picked(window, state, line),
        Message::PopupHovered(line) => {
            window.popup_line = line;
            if window.popup == Some(Popup::Tool) {
                desk::rust_menu_hovered(window, state, line);
            }
        }
        Message::ClosePopup => close_popup(window, state),

        Message::Device(at) => {
            window.device_index = at;
            desk::refresh_capabilities(window, state);
        }
        Message::RefreshDevices => desk::reset_and_refresh(window, state),
        Message::Mode(at) => {
            window.mode_index = at;
            desk::adjust_changed();
            desk::update_crop_info(window, state);
        }
        Message::Section(part) => {
            let opened = match part {
                Part::Filter => &mut window.filter_opened,
                Part::Crop => &mut window.crop_opened,
                Part::Color => &mut window.color_opened,
            };
            *opened = !*opened;
        }
        Message::Descreen(on) => {
            window.descreen = on;
            desk::filter_changed(window, state);
        }
        Message::Sharpen(at) => {
            window.sharpen_index = at;
            desk::filter_changed(window, state);
        }
        Message::CropSize(at) => {
            window.crop_size_index = at;
            crop_size_chosen(window, state);
        }
        Message::CropTyped(field, text) => crop_typed(window, state, field, text),
        Message::Balance(at) => {
            window.balance_index = at;
            desk::adjust_changed();
        }
        Message::AutoLevels(on) => {
            window.auto_levels = on;
            desk::adjust_changed();
        }
        Message::Brightness(value) => {
            window.brightness = value;
            desk::adjust_changed();
        }
        Message::Contrast(value) => {
            window.contrast = value;
            desk::adjust_changed();
        }
        Message::Threshold(value) => {
            window.threshold = value;
            desk::adjust_changed();
        }
        Message::Invert(on) => {
            window.invert = on;
            desk::adjust_changed();
        }
        Message::ResetColors => desk::reset_colors(window),
        Message::PrescanPressed => desk::start_or_abort(window, state),

        Message::SpinTyped(id, text) => {
            if let Ok(value) = text.trim().parse::<i32>() {
                let (least, most) = id.range(window);
                spin(window, state, id, value.clamp(least, most));
            }
            window.typing = Some((id, text));
        }
        Message::SpinStep(id, by) => {
            let (least, most) = id.range(window);
            let value = id.value(window).saturating_add(by).clamp(least, most);
            spin(window, state, id, value);
        }

        Message::Pane(event) => pane(window, state, event),
        Message::CropPlus => {
            if let Some(line) = window.crop_add_card {
                card_add(window, state, line);
            }
        }
        Message::ZoomPressed => window.pane.toggle_actual(),

        Message::Group(at) => {
            lock(state).session.choose_filter(at);
            desk::refresh_session(window, state);
        }
        Message::CardPressed(index) => {
            window.card_shift = 0.0;
            window.drag = Some(Drag::Card {
                index,
                from: mouse().1,
                moved: false,
            });
        }
        Message::CardTicked(index, on) => {
            if let Some(key) = desk::card_at(state, index) {
                lock(state).session.set_tick(key, on);
                desk::refresh_cards(window, state);
                desk::refresh_commands(window, state);
            }
        }
        Message::CardRemove(index) => {
            if let Some(key) = desk::card_at(state, index) {
                desk::remove_card(window, state, key);
            }
        }
        Message::CardAdd(index) => card_add(window, state, index),
        Message::CardsScrolled(down) => window.cards_scroll = down,
        Message::SplitterPressed(which) => {
            let width = match which {
                Splitter::Left => window.left_width,
                Splitter::Right => window.right_width,
            };
            window.drag = Some(Drag::Splitter(which, mouse().0, width));
        }

        Message::SaveTab(at) => {
            window.save_tab = at;
            desk::update_save_page(window, state);
        }
        Message::SavePdfOne(on) => {
            window.save_pdf_one = on;
            desk::update_save_page(window, state);
        }
        Message::SaveTiffOne(on) => {
            window.save_tiff_one = on;
            desk::update_save_page(window, state);
        }
        Message::SaveTiff(at) => window.save_tiff_index = at,
        Message::SaveFolder(text) => {
            window.save_folder = text;
            desk::update_save_page(window, state);
        }
        Message::SaveBrowse => {
            if let Some(folder) = desk::pick_folder(&window.save_folder) {
                window.save_folder = folder;
                desk::update_save_page(window, state);
            }
        }
        Message::SaveGo => desk::save_go(window, state, None),
        Message::SaveAs => desk::save_as(window, state),
        Message::SaveCancel => desk::close_save_page(window, state),

        Message::SettingsRemember(on) => window.settings_remember = on,
        Message::SettingsFolder(text) => window.settings_folder = text,
        Message::SettingsTiff(at) => window.settings_tiff = at,
        Message::SettingsPercent(text) => window.settings_percent = text,
        Message::SettingsBrowse => {
            if let Some(folder) = desk::pick_folder(&window.settings_folder) {
                window.settings_folder = folder;
            }
        }
        Message::SettingsDone(ok) => desk::settings_done(window, state, ok),
        Message::NumberText(text) => window.number_text = text,
        Message::NumberDone(ok) => desk::number_done(window, state, ok),

        Message::Printer(at) => {
            window.printer_index = at;
            desk::printer_chosen(window, state);
        }
        Message::PrinterProperties => desk::printer_properties(window, state),
        Message::PrintDone(ok) => desk::print_done(window, state, ok),
        Message::SheetStep(step) => desk::sheet_step(window, state, step),
        Message::SheetPressed(x, y) => {
            desk::print_drag_start(window, state, x, y);
            window.sheet_drag = Some((x, y));
        }
        Message::SheetMoved(x, y) => {
            if let Some((fx, fy)) = window.sheet_drag {
                if window.sheet_view.magnified() {
                    window.sheet_drag = Some((x, y));
                    desk::sheet_looked(window, state, |view, paper| {
                        view.pan_by((x - fx, y - fy), paper);
                    });
                } else {
                    desk::print_drag(window, state, x - fx, y - fy);
                }
            }
        }
        Message::SheetReleased => window.sheet_drag = None,
        Message::SheetClicked(x, y) => {
            window.sheet_drag = None;
            desk::sheet_looked(window, state, |view, paper| view.click((x, y), paper));
        }
        Message::SheetWheel(notches) => {
            desk::sheet_looked(window, state, |view, paper| view.wheel(notches, paper));
        }
        Message::SheetZoom(at) => {
            desk::sheet_looked(window, state, |view, paper| view.choose(at, paper));
        }
        Message::PrintStop => desk::print_cancel(window),
        message => print_control(window, state, message),
    }
}

/// The controls of the Print window that only change how the sheets are laid out, and what the
/// window itself reports.
fn print_control(window: &mut MainWindow, state: &SharedState, message: Message) {
    match message {
        Message::PrintRange(which) => window.print_range = which,
        Message::PrintReverse(on) => window.print_reverse = on,
        Message::PrintSubset(at) => window.subset_index = at,
        Message::PrintCollate(on) => window.print_collate = on,
        Message::PrintScale(at) => {
            window.scale_index = at;
            if let Some(ScaleChoice::Percent(value)) = ScaleChoice::all().get(at) {
                window.print_percent = value.to_string();
            }
        }
        Message::PrintPercent(text) => percent_typed(window, text),
        Message::PrintArrange(at) => window.arrange_index = at,
        Message::PrintRotate(at) => window.rotate_index = at,
        Message::PrintAutoRotate(on) => window.print_auto_rotate = on,
        Message::PrintAutoCenter(on) => window.print_auto_center = on,
        Message::PrintX(text) => window.print_pos_x = text,
        Message::PrintY(text) => window.print_pos_y = text,
        Message::PrintNudge(PrintNumber::Percent, by) => {
            let now = parse_percent(&window.print_percent).unwrap_or(100.0);
            let next = (now + f64::from(by)).clamp(1.0, 1000.0);
            percent_typed(window, ((next * 100.0).round() / 100.0).to_string());
        }
        Message::PrintNudge(PrintNumber::X, by) => nudge(&mut window.print_pos_x, by),
        Message::PrintNudge(PrintNumber::Y, by) => nudge(&mut window.print_pos_y, by),
        Message::PrintResolution(at) => window.resolution_index = at,
        Message::PrintWhat(at) => window.what_index = at,
        message => return itself(window, state, message),
    }
    desk::update_print(window, state);
}

/// A percentage was typed: the list shows its line, or "Custom percentage".
fn percent_typed(window: &mut MainWindow, text: String) {
    if let Some(value) = parse_percent(&text) {
        window.scale_index = ScaleChoice::Percent(value).list_index();
    }
    window.print_percent = text;
}

/// An arrow of a position box: a millimetre more or less.
fn nudge(position: &mut String, by: i32) {
    let next = (desk::millimetres(position) + f64::from(by)).clamp(0.0, 2000.0);
    *position = format!("{next:.1}");
}

/// What the window itself reports: the mouse while something is dragged, keys, its size.
fn itself(window: &mut MainWindow, state: &SharedState, message: Message) {
    match message {
        Message::MouseMoved(x, y) => dragged(window, x, y),
        Message::MouseReleased => dropped(window, state),
        Message::Modifiers(modifiers) => window.modifiers = modifiers,
        Message::Key(key, modifiers) => key_pressed(window, state, &key, modifiers),
        Message::Ants => window.ants = (window.ants + 1) % 8,
        Message::Sized(w, h) => (window.width, window.height) = (w, h),
        Message::Rescaled(factor) => window.scale_factor = factor,
        Message::Opened(factor) => {
            window.scale_factor = factor;
            desk::place_window(window, state);
        }
        Message::CloseRequested if desk::maybe_discard(window, state) => {
            desk::stop_and_remember(window, state);
            window.quit = true;
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ menus

/// Where a tool's button begins in the main toolbar, in pixels.
fn tool_left(action: Action) -> f32 {
    let mut left = 2.0;
    for slot in toolbar::MAIN_TOOLBAR {
        match slot {
            Some(tool) if *tool == action => break,
            Some(Action::MeasureTool | Action::StraightenTool) => left += TOOL + TOOL_ARROW + 1.0,
            Some(_) => left += TOOL + 1.0,
            None => left += TOOL_LINE + 1.0,
        }
    }
    left
}

fn open_popup(window: &mut MainWindow, popup: Popup) {
    window.popup_line = None;
    window.popup_at = match popup {
        Popup::Prescan => (
            window.left_width - TOOL - 4.0,
            window.height - STATUS - PRESCAN_BAR + 2.0,
        ),
        Popup::Zoom => (mouse().0 - 60.0, window.height - STATUS),
        _ => mouse(),
    };
    window.popup = Some(popup);
}

fn close_popup(window: &mut MainWindow, state: &SharedState) {
    if window.popup.take() == Some(Popup::Tool) {
        desk::rust_menu_hovered(window, state, None);
    }
    window.popup_line = None;
}

fn popup_picked(window: &mut MainWindow, state: &SharedState, line: usize) {
    let Some(popup) = window.popup.take() else {
        return;
    };
    window.popup_line = None;
    match popup {
        Popup::Bar(at) => {
            let command = window
                .menus
                .get(at)
                .and_then(|m| m.items.get(line))
                .and_then(|slot| slot.command);
            if let Some(action) = command {
                desk::dispatch(window, action, state);
            }
        }
        Popup::Prescan => prescan_dpi(window, state, line),
        Popup::Card(index) => {
            let Some(key) = desk::card_at(state, index) else {
                return;
            };
            let list = match key {
                CardKey::Batch(_) => menu::MOTHER_CARD_MENU,
                CardKey::Scan(_) => menu::SCAN_CARD_MENU,
            };
            if let Some(command) = list.get(line).copied() {
                desk::card_command(window, state, key, command);
            }
            desk::refresh_commands(window, state);
        }
        Popup::Add(index) => {
            // the first line is a title
            let dpi = line.checked_sub(1).and_then(|at| {
                lock(state)
                    .capabilities
                    .as_ref()
                    .and_then(|c| c.resolutions.get(at).copied())
            });
            if let (Some(CardKey::Batch(batch)), Some(dpi)) = (desk::card_at(state, index), dpi) {
                desk::add_from(window, state, batch, Some(dpi));
            }
        }
        Popup::Tool => desk::rust_menu_picked(window, state, line),
        Popup::Zoom => match ZOOMS.get(line).and_then(|(_, percent)| *percent) {
            Some(percent) => {
                window.pane.forget_zoom();
                window.pane.set_percent(percent);
            }
            None => window.pane.fit(),
        },
    }
}

/// The lines of the zoom button's menu: the words, and the percentage (`None`: fit).
pub const ZOOMS: &[(&str, Option<f32>)] = &[
    ("Fit to Window", None),
    ("1:1 (100 %)", Some(100.0)),
    ("200 %", Some(200.0)),
    ("400 %", Some(400.0)),
    ("800 %", Some(800.0)),
];

fn prescan_dpi(window: &mut MainWindow, state: &SharedState, line: usize) {
    let picked = {
        let st = lock(state);
        st.capabilities.as_ref().and_then(|caps| {
            scan::dpi_menu_lines(&caps.resolutions, st.mode)
                .get(line)
                .copied()
        })
    };
    if let Some(DpiMenuLine::Choice(mode, _)) = picked {
        {
            let mut st = lock(state);
            st.mode = mode;
            st.store.put_flag(Setting::FullScan, mode.is_full());
            st.store
                .put_text(Setting::PreviewResolution, &mode.dpi().to_string());
        }
        desk::update_dpi_menu(window, state);
        desk::refresh_commands(window, state);
    }
}

// ------------------------------------------------------------------ the settings column

fn spin(window: &mut MainWindow, state: &SharedState, id: SpinId, value: i32) {
    match id {
        SpinId::SaveQuality => window.save_quality = value,
        SpinId::SettingsQuality => window.settings_quality = value,
        SpinId::Gamma => {
            window.gamma = value as f32 / 100.0;
            desk::adjust_changed();
        }
        SpinId::PrintFirst => {
            window.print_range = 3;
            window.print_first = value;
            window.print_last = window.print_last.max(value);
            desk::update_print(window, state);
        }
        SpinId::PrintLast => {
            window.print_range = 3;
            window.print_last = value;
            window.print_first = window.print_first.min(value);
            desk::update_print(window, state);
        }
        SpinId::PrintCopies => {
            window.print_copies = value;
            desk::update_print(window, state);
        }
    }
}

fn crop_size_chosen(window: &mut MainWindow, state: &SharedState) {
    match CropSize::ALL.get(window.crop_size_index) {
        Some(CropSize::WholeBed) => desk::dispatch(window, Action::WholeBed, state),
        Some(CropSize::Auto) => desk::dispatch(window, Action::FindOriginals, state),
        Some(CropSize::Manual) | None => {}
        Some(other) => {
            if let Some(size) = other.size_mm() {
                let bed = lock(state).bed();
                lock(state).crop = scan::centered(size, bed.w, bed.h);
                desk::set_crop_fields(window, state);
            }
        }
    }
}

/// A box of the Crop section: the crop box follows, but the box typed in keeps the person's
/// own words ("12." must not become "12.0" under their fingers).
fn crop_typed(window: &mut MainWindow, state: &SharedState, field: CropField, text: String) {
    fn boxed(window: &mut MainWindow, field: CropField) -> &mut String {
        match field {
            CropField::X => &mut window.crop_x,
            CropField::Y => &mut window.crop_y,
            CropField::W => &mut window.crop_w,
            CropField::H => &mut window.crop_h,
        }
    }
    boxed(window, field).clone_from(&text);
    let number = |t: &str| {
        t.trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    };
    if number(&text).is_none() {
        return;
    }
    let of = |t: &str| number(t).unwrap_or(0.0);
    let bed = lock(state).bed();
    let rect = Rect::new(
        of(&window.crop_x),
        of(&window.crop_y),
        of(&window.crop_w),
        of(&window.crop_h),
    )
    .clamped(bed.w, bed.h);
    lock(state).crop = rect;
    window.crop_size_index = 1;
    desk::set_crop_fields(window, state);
    *boxed(window, field) = text;
}

// ------------------------------------------------------------------ the middle view

fn pane(window: &mut MainWindow, state: &SharedState, event: PaneEvent) {
    match event {
        PaneEvent::Resized(w, h) => {
            window.pane.size = (w, h);
            window.pane.settle();
        }
        PaneEvent::Wheel(notches, x, y) if window.has_image => window.pane.wheel(notches, x, y),
        PaneEvent::Double if window.has_image => window.pane.fit(),
        PaneEvent::Press(button, x, y) if window.has_image => {
            let bar = window.pane.bar_at(x, y);
            if let (MouseButton::Left, Some(axis)) = (button, bar) {
                window.pane.bar_press(axis, x, y);
            } else if button == MouseButton::Middle
                || window.view_hold
                || window.modifiers.control()
            {
                window.pane.pan_start(x, y);
            } else if !window.pane.on_picture(x, y) {
            } else if window.crop_draggable {
                let shown = lock(state).shown();
                let mut st = lock(state);
                st.crop_drag = Some(CropDrag::press(
                    shown.to_display(st.crop),
                    window.pane.to_mm(x, y),
                    near(window),
                    shown.size(),
                ));
            } else if !window.show_crop {
                let (fx, fy) = window.pane.to_part(x, y);
                let shift = window.modifiers.shift();
                desk::view_press(window, state, fx, fy, shift);
            }
        }
        PaneEvent::Moved(x, y) => pane_moved(window, state, x, y),
        PaneEvent::Release(_, x, y) => pane_released(window, state, x, y),
        _ => {}
    }
}

/// How near an edge of the crop box counts, in mm.
fn near(window: &MainWindow) -> (f64, f64) {
    let (kx, ky) = window.pane.px_per_mm();
    (f64::from(NEAR / kx), f64::from(NEAR / ky))
}

fn pane_moved(window: &mut MainWindow, state: &SharedState, x: f32, y: f32) {
    if window.pane.dragging() {
        window.pane.drag_to(x, y);
        return;
    }
    let (shown, crop, drag) = {
        let st = lock(state);
        (st.shown(), st.crop, st.crop_drag)
    };
    let at = window.pane.to_mm(x, y);
    if let Some(drag) = drag {
        let rect = drag.at(at, shown.size());
        desk::show_crop_box(window, shown.to_bed(rect), rect);
    } else if window.crop_draggable {
        window.crop_pointer = window.pane.on_picture(x, y).then(|| {
            cropbox::grip_at(shown.to_display(crop), at, near(window), shown.size()).pointer()
        });
    } else if !window.show_crop {
        let (fx, fy) = window.pane.to_part(x, y);
        let shift = window.modifiers.shift();
        desk::view_move(window, state, fx, fy, shift);
    }
}

fn pane_released(window: &mut MainWindow, state: &SharedState, x: f32, y: f32) {
    if window.pane.dragging() {
        window.pane.drag_end();
        return;
    }
    let drag = lock(state).crop_drag.take();
    if let Some(drag) = drag {
        let shown = lock(state).shown();
        let rect = shown.to_bed(drag.release(window.pane.to_mm(x, y), shown.size()));
        let changed = lock(state).crop != rect;
        lock(state).crop = rect;
        if changed {
            window.crop_size_index = 1;
        }
        desk::set_crop_fields(window, state);
    } else if !window.show_crop && lock(state).gestures.dragging() {
        let (fx, fy) = window.pane.to_part(x, y);
        desk::view_release(window, state, fx, fy, mouse());
    }
}

// ------------------------------------------------------------------ cards, drags, keys

/// The + of a mother: cuts out of a full scan at once, or asks for the resolution first.
fn card_add(window: &mut MainWindow, state: &SharedState, index: usize) {
    if window.cards.get(index).is_some_and(|card| !card.full) {
        open_popup(window, Popup::Add(index));
    } else if let Some(CardKey::Batch(batch)) = desk::card_at(state, index) {
        desk::add_from(window, state, batch, None);
    }
}

fn dragged(window: &mut MainWindow, x: f32, y: f32) {
    match window.drag {
        Some(Drag::Splitter(which, from, width)) => {
            let by = x - from;
            match which {
                Splitter::Left => window.left_width = (width + by).clamp(COLUMN.0, COLUMN.1),
                Splitter::Right => window.right_width = (width - by).clamp(COLUMN.0, COLUMN.1),
            }
        }
        Some(Drag::Card { index, from, moved }) => {
            let free = !window.cards_locked && window.cards.get(index).is_some_and(|c| !c.mother);
            let moved = moved || (free && (y - from).abs() > CARD_SLACK);
            window.drag = Some(Drag::Card { index, from, moved });
            window.card_shift = if moved { y - from } else { 0.0 };
            // near the list's top or bottom edge it scrolls (ScanIt's own `_drag_to`)
            if moved && y < MENU_BAR + TOOLBAR + EDGE {
                window.cards_scroll_by = -20.0;
            } else if moved && y > window.height - STATUS - TOOLBAR - EDGE {
                window.cards_scroll_by = 20.0;
            }
        }
        None => {}
    }
}

fn dropped(window: &mut MainWindow, state: &SharedState) {
    let shift = std::mem::take(&mut window.card_shift);
    let Some(Drag::Card { index, moved, .. }) = window.drag.take() else {
        return;
    };
    if moved {
        desk::card_dropped(window, state, index, shift);
        return;
    }
    if lock(state).save_target.is_some() {
        return;
    }
    if let Some(key) = desk::card_at(state, index) {
        lock(state).session.click(key, window.modifiers.control());
        desk::refresh_session(window, state);
    }
}

fn key_pressed(
    window: &mut MainWindow,
    state: &SharedState,
    key: &iced::keyboard::Key,
    modifiers: iced::keyboard::Modifiers,
) {
    use iced::keyboard::Key as Pressed;
    use iced::keyboard::key::Named as Name;
    if window.popup.is_some() {
        if matches!(key, Pressed::Named(Name::Escape)) {
            close_popup(window, state);
        }
        return;
    }
    let on_view = window.has_image && !window.covered() && !window.save_visible;
    if on_view && window.crop_draggable {
        let way = match key {
            Pressed::Named(Name::ArrowLeft) => Some((-1, 0)),
            Pressed::Named(Name::ArrowRight) => Some((1, 0)),
            Pressed::Named(Name::ArrowUp) => Some((0, -1)),
            Pressed::Named(Name::ArrowDown) => Some((0, 1)),
            _ => None,
        };
        if let Some(way) = way {
            desk::crop_key(window, state, way, modifiers.shift(), modifiers.control());
            return;
        }
    }
    if on_view && !window.show_crop {
        let marked = {
            let st = lock(state);
            st.gestures.chosen.is_some() || st.gestures.line.is_some()
        };
        match key {
            Pressed::Named(Name::Delete | Name::Backspace) => {
                desk::view_key(window, state, true);
                return;
            }
            Pressed::Named(Name::Escape) if marked => {
                desk::view_key(window, state, false);
                return;
            }
            _ => {}
        }
    }
    let mods = Mods {
        ctrl: modifiers.control(),
        shift: modifiers.shift(),
        alt: modifiers.alt(),
    };
    let key = match key {
        Pressed::Named(Name::Escape) => Key::Named(Named::Escape),
        Pressed::Named(Name::F5) => Key::Named(Named::F5),
        Pressed::Named(Name::F6) => Key::Named(Named::F6),
        Pressed::Character(text) => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Key::Char(c),
                _ => return,
            }
        }
        _ => return,
    };
    desk::shortcut(window, state, key, mods);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use iced::keyboard::Modifiers;

    fn open() -> (MainWindow, SharedState) {
        let (mut window, state) = desk::open(true, Store::in_memory());
        handle(
            &mut window,
            &state,
            Message::Pane(PaneEvent::Resized(800.0, 600.0)),
        );
        (window, state)
    }

    /// A window with one full scan of the demo bed, as if it had just been scanned.
    fn scanned() -> (MainWindow, SharedState) {
        let (mut window, state) = open();
        desk::demo_group(&mut window, &state);
        (window, state)
    }

    #[test]
    fn it_opens_with_the_demo_scanner() {
        let (window, _) = open();
        assert_eq!(window.device_items.len(), 1);
        assert!(!window.device_trouble);
        assert!(window.prescan_enabled);
        assert_eq!(window.menus.len(), 5);
        assert!(!window.has_image);
    }

    #[test]
    fn dragging_a_corner_changes_the_crop_box() {
        let (mut window, state) = scanned();
        assert!(window.has_image && window.crop_draggable);
        let before = lock(&state).crop;
        let area = window.crop_area();
        let (x, y) = (area.x + area.w, area.y + area.h);
        for event in [
            PaneEvent::Moved(x, y),
            PaneEvent::Press(MouseButton::Left, x - 1.0, y - 1.0),
            PaneEvent::Moved(x - 60.0, y - 60.0),
            PaneEvent::Release(MouseButton::Left, x - 60.0, y - 60.0),
        ] {
            handle(&mut window, &state, Message::Pane(event));
        }
        let after = lock(&state).crop;
        assert!(after.w < before.w && after.h < before.h, "{after:?}");
        assert_eq!(window.crop_size_index, 1);
    }

    #[test]
    fn typing_a_crop_width_keeps_the_words() {
        let (mut window, state) = scanned();
        handle(
            &mut window,
            &state,
            Message::CropTyped(CropField::W, "50.".to_owned()),
        );
        assert_eq!(window.crop_w, "50.");
        assert!((lock(&state).crop.w - 50.0).abs() < 1e-6);
    }

    #[test]
    fn a_number_box_keeps_what_is_typed_and_stays_in_range() {
        let (mut window, state) = open();
        let id = SpinId::SaveQuality;
        handle(&mut window, &state, Message::SpinTyped(id, "5".to_owned()));
        assert_eq!(window.save_quality, 10);
        assert_eq!(window.typing, Some((id, "5".to_owned())));
        handle(&mut window, &state, Message::SpinStep(id, 1));
        assert_eq!((window.save_quality, &window.typing), (11, &None));
    }

    #[test]
    fn escape_closes_a_menu_first() {
        let (mut window, state) = open();
        handle(&mut window, &state, Message::BarPressed(1));
        assert_eq!(window.popup, Some(Popup::Bar(1)));
        handle(&mut window, &state, Message::BarHovered(2));
        assert_eq!(window.popup, Some(Popup::Bar(2)));
        let escape = iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape);
        handle(
            &mut window,
            &state,
            Message::Key(escape, Modifiers::default()),
        );
        assert_eq!(window.popup, None);
    }

    #[test]
    fn a_click_on_a_card_shows_it_and_the_plus_cuts() {
        let (mut window, state) = scanned();
        handle(&mut window, &state, Message::CropPlus);
        assert_eq!(
            window.cards.len(),
            2,
            "the group and the scan cut out of it"
        );
        handle(&mut window, &state, Message::CardPressed(1));
        handle(&mut window, &state, Message::MouseReleased);
        assert!(window.cards.get(1).is_some_and(|c| c.selected));
        assert!(!window.show_crop, "a scan is shown, not the bed");
    }

    #[test]
    fn a_typed_percentage_finds_its_line_and_the_arrows_count() {
        let (mut window, state) = open();
        let mut tell = |message| {
            handle(&mut window, &state, message);
            (window.scale_index, window.print_percent.clone())
        };
        let custom = ScaleChoice::list_labels().len() - 1;
        assert_eq!(tell(Message::PrintScale(3)), (3, "800".to_owned()));
        let typed = tell(Message::PrintPercent("137".to_owned()));
        assert_eq!(typed, (custom, "137".to_owned()));
        let up = tell(Message::PrintNudge(PrintNumber::Percent, 1));
        assert_eq!(up, (custom, "138".to_owned()));
        // not a number yet: the line stays, the words are kept
        let half = tell(Message::PrintPercent(String::new()));
        assert_eq!(half, (custom, String::new()));
        handle(&mut window, &state, Message::PrintNudge(PrintNumber::X, -1));
        assert_eq!(window.print_pos_x, "0.0");
    }

    #[test]
    fn the_columns_keep_their_limits() {
        let (mut window, state) = open();
        note_mouse(230.0, 100.0);
        handle(
            &mut window,
            &state,
            Message::SplitterPressed(Splitter::Left),
        );
        handle(&mut window, &state, Message::MouseMoved(9000.0, 100.0));
        assert_eq!(window.left_width, COLUMN.1);
        handle(&mut window, &state, Message::MouseReleased);
        assert_eq!(window.drag, None);
    }
}
