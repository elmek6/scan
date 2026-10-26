//! The scans of this session and their groups, without Slint: ScanIt's `MainWindow.scans`,
//! `batches`, its undo/redo snapshots and the `SessionPanel`'s list (which group is listed,
//! which cards are ticked, which one is shown, the order the cards were dragged into). The
//! window only draws [`Session::rows`] and calls the methods here, so all of it is tested
//! without a window.
//!
//! Every prescan or full scan of the whole bed makes a group (a *batch*): its card (the
//! mother) comes first, the scans made from it (its children) follow it. Pictures added from
//! files without a group come last. Pictures are never changed in place (`AGENTS.md`
//! değişmez 1): a scan holds its picture in an [`Arc`], so a snapshot is a cheap copy.

use std::sync::Arc;

use scanplus_core::model::{ColorMode, MM_PER_INCH, Source};
use scanplus_core::process::{
    Adjustments, Rotation, Sharpen, angled_size, normal_angle, oriented, reangled,
};
use scanplus_core::rulers::{Ruler, Turn};
use scanplus_core::session::{ScanSettings, Timestamp, stamp_name};
use scanplus_raster::{ColorSpace, Picture};

/// No more undo steps than this are kept (ScanIt's own `UNDO_STEPS`).
pub const UNDO_STEPS: usize = 50;
/// The panes show a copy no bigger than this on a side; corrections are redone on save
/// (ScanIt's own `DISPLAY_MAX`).
pub const DISPLAY_MAX: u32 = 1600;
/// The picture of a mother card, in px (ScanIt's own `THUMB`).
pub const THUMB: u32 = 150;
/// The picture of a scan card, smaller than its mother's (ScanIt's own `CHILD_THUMB`).
pub const CHILD_THUMB: u32 = 130;
/// No scan is resized to more pixels than this (a 600 dpi A3 is about 70 million).
pub const MAX_PIXELS: u64 = 400_000_000;

/// The key of a group (a prescan or full scan of the whole bed); its number is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BatchKey(pub u32);

/// The key of one scan of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScanKey(pub u32);

/// A card of the list: a group's mother, or a scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardKey {
    /// A group's mother card.
    Batch(BatchKey),
    /// A scan card.
    Scan(ScanKey),
}

/// How a group's picture was made, to tell whether a scan can be cut out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewInfo {
    /// Its resolution.
    pub dpi: u32,
    /// The mode the scanner was asked for (gray for black and white).
    pub mode: ColorMode,
    /// Where it was scanned from.
    pub source: Source,
}

/// One prescan or full scan of the whole bed: the mother of the scans cut or scanned from it.
#[derive(Debug, Clone)]
pub struct Batch {
    /// Its key.
    pub key: BatchKey,
    /// The whole bed as it came from the scanner.
    pub image: Arc<Picture>,
    /// A copy no bigger than [`DISPLAY_MAX`] on a side, for the view.
    pub small: Arc<Picture>,
    /// How it was made.
    pub info: PreviewInfo,
    /// A full scan (scans are cut out of it), not a quick prescan (scans are made again).
    pub full: bool,
    /// When it was made.
    pub when: Timestamp,
    /// Its card's picture, with the corrections of the preview.
    pub thumb: Arc<Picture>,
}

impl Batch {
    /// The card's caption and the group drop-down's line, e.g. `1. Full scan 300 dpi`.
    #[must_use]
    pub fn caption(&self) -> String {
        format!(
            "{}. {} {} dpi",
            self.key.0,
            if self.full { "Full scan" } else { "Prescan" },
            self.info.dpi
        )
    }

    /// The card's tooltip.
    #[must_use]
    pub fn tip(&self) -> String {
        format!(
            "Group {}: {} of the whole bed, {} dpi, {}, {:02}:{:02}:{:02}",
            self.key.0,
            if self.full { "full scan" } else { "prescan" },
            self.info.dpi,
            self.info.mode.label().to_lowercase(),
            self.when.hour,
            self.when.minute,
            self.when.second
        )
    }

    /// The name its whole bed is saved under.
    #[must_use]
    pub fn file_name(&self) -> String {
        stamp_name(self.when)
    }
}

/// A scan of this session as it came from the scanner, with the settings it was made with
/// (`AGENTS.md` değişmez 4); the corrections are applied when it is shown or saved.
#[derive(Debug, Clone)]
pub struct RawScan {
    /// Its key.
    pub key: ScanKey,
    /// Date and time, e.g. `2026_10_03-13_54.43` (or a file's name for an added picture).
    pub name: String,
    /// The picture as it came from the scanner.
    pub image: Arc<Picture>,
    /// A copy no bigger than [`DISPLAY_MAX`] on a side, for the view.
    pub small: Arc<Picture>,
    /// Its resolution; changes when the picture is resized to a ruler.
    pub dpi: f64,
    /// The scanner's name.
    pub scanner: String,
    /// The settings it was made with.
    pub settings: ScanSettings,
    /// Whether it was saved since it last changed.
    pub saved: bool,
    /// Rulers, in finished-picture pixels.
    pub rulers: Vec<Ruler>,
    /// The group it was made from.
    pub batch: Option<BatchKey>,
    /// Its card's picture, finished with its own corrections.
    pub thumb: Arc<Picture>,
}

impl RawScan {
    /// The corrections it is finished with (its own mode included).
    #[must_use]
    pub fn adjust(&self) -> Adjustments {
        Adjustments {
            mode: self.settings.mode,
            ..self.settings.adjust
        }
    }

    /// Width and height once turned by quarter turns, before its fine turn.
    #[must_use]
    pub fn straight_size(&self) -> (u32, u32) {
        let (w, h) = (self.image.width, self.image.height);
        if matches!(
            self.settings.adjust.rotation,
            Rotation::Right | Rotation::Left
        ) {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// Width and height once turned (a fine turn makes it larger).
    #[must_use]
    pub fn finished_size(&self) -> (u32, u32) {
        let (w, h) = self.straight_size();
        angled_size(w, h, self.settings.adjust.angle)
    }

    /// Its finished size in mm.
    #[must_use]
    pub fn size_mm(&self) -> (f64, f64) {
        let (w, h) = self.finished_size();
        let k = MM_PER_INCH / self.dpi.max(1.0);
        (f64::from(w) * k, f64::from(h) * k)
    }

    /// Makes the card's picture again from [`RawScan::small`], the scan's own corrections and
    /// its rulers (ScanIt's own `thumbnail_of`).
    pub fn refresh_thumb(&mut self) {
        let picture = card_picture(&self.small, &self.adjust(), CHILD_THUMB);
        self.thumb = Arc::new(self.with_rulers(&picture));
    }

    /// How many pixels of `shown` (the scan finished at a smaller size) make one pixel of the
    /// finished scan.
    #[must_use]
    pub fn shown_scale(&self, shown: &Picture) -> f64 {
        let (w, h) = self.finished_size();
        f64::from(shown.width.max(shown.height)) / f64::from(w.max(h).max(1))
    }

    /// `shown` (the scan finished at any size) with the scan's rulers drawn in at that size.
    #[must_use]
    pub fn with_rulers(&self, shown: &Picture) -> Picture {
        let k = self.shown_scale(shown);
        let rulers: Vec<Ruler> = self.rulers.iter().map(|r| r.scaled(k)).collect();
        scanplus_raster::burn_rulers(shown, &rulers, self.dpi * k)
    }
}

/// `picture` shrunk so neither side exceeds `max_side`, by averaging the pixels each new pixel
/// covers (a box filter: a picture for the screen, not a file compared against Python's). A
/// picture already small enough is returned as it is. A one-bit picture comes back gray.
#[must_use]
pub fn shrink(picture: &Picture, max_side: u32) -> Picture {
    let (w, h) = (picture.width.max(1), picture.height.max(1));
    if w.max(h) <= max_side || picture.data.is_empty() {
        return picture.clone();
    }
    let scale = f64::from(max_side) / f64::from(w.max(h));
    let nw = ((f64::from(w) * scale).round() as u32).clamp(1, max_side);
    let nh = ((f64::from(h) * scale).round() as u32).clamp(1, max_side);
    let channels = picture.channels();
    let mut sums = vec![0u64; nw as usize * nh as usize * channels];
    let mut counts = vec![0u32; nw as usize * nh as usize];
    let src_w = picture.width as usize;
    for y in 0..picture.height as usize {
        let ty = (y as u64 * u64::from(nh) / u64::from(h)) as usize;
        for x in 0..src_w {
            let tx = (x as u64 * u64::from(nw) / u64::from(w)) as usize;
            let t = ty * nw as usize + tx;
            let s = (y * src_w + x) * channels;
            if let (Some(px), Some(count)) = (picture.data.get(s..s + channels), counts.get_mut(t))
            {
                *count += 1;
                for (c, v) in px.iter().enumerate() {
                    if let Some(sum) = sums.get_mut(t * channels + c) {
                        *sum += u64::from(*v);
                    }
                }
            }
        }
    }
    let data: Vec<u8> = sums
        .iter()
        .enumerate()
        .map(|(i, sum)| {
            let count = u64::from(counts.get(i / channels).copied().unwrap_or(1).max(1));
            ((sum + count / 2) / count).min(255) as u8
        })
        .collect();
    let space = if picture.space == ColorSpace::Bilevel {
        ColorSpace::Gray
    } else {
        picture.space
    };
    Picture::from_bytes(nw, nh, space, data)
}

/// A card's picture: `small` shrunk to the card's size, then corrected with `adjust`.
#[must_use]
pub fn card_picture(small: &Picture, adjust: &Adjustments, size: u32) -> Picture {
    // corrected at twice the card's size, so a sharpening or descreen still shows
    let corrected = scanplus_raster::apply(&shrink(small, size.saturating_mul(2)), adjust);
    shrink(&corrected, size)
}

/// `name`, or `name-2`, `name-3` ... when two scans are made in the same second.
#[must_use]
pub fn unique_name(name: &str, taken: &[&str]) -> String {
    if !taken.contains(&name) {
        return name.to_owned();
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{name}-{n}");
        if !taken.contains(&candidate.as_str()) {
            return candidate;
        }
        n = n.saturating_add(1);
    }
}

/// What a change of the scans was, as the Edit menu names it ("Undo Rotate Right").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// A prescan made a new group.
    Prescan,
    /// A full scan made a new group.
    FullScan,
    /// A scan was added to a group.
    AddScan,
    /// A picture file was added.
    AddPicture,
    /// One scan was removed with its card's cross.
    RemoveScan,
    /// A group was removed with its scans.
    RemoveGroup,
    /// The ticked cards were deleted.
    Delete,
    /// A card was dragged to another place.
    MoveScan,
    /// The Filter section changed some scans.
    Filter,
    /// Scans were turned or flipped.
    Turn(Turn),
    /// A scan was straightened by a fine turn.
    Straighten,
    /// A ruler was laid, changed or removed.
    Ruler,
    /// A scan was resized to a ruler.
    ResizePicture,
}

impl Change {
    /// The name shown after Undo / Redo.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Prescan => "Prescan",
            Self::FullScan => "Full Scan",
            Self::AddScan => "Add Scan",
            Self::AddPicture => "Add Picture",
            Self::RemoveScan => "Remove Scan",
            Self::RemoveGroup => "Remove Group",
            Self::Delete => "Delete",
            Self::MoveScan => "Move Scan",
            Self::Filter => "Filter",
            Self::Turn(turn) => turn.label(),
            Self::Straighten => "Straighten",
            Self::Ruler => "Ruler",
            Self::ResizePicture => "Resize Picture",
        }
    }
}

/// One setting of the Filter section, as it was changed (only that one goes to the scans).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterChange {
    /// Descreen on or off.
    Descreen(bool),
    /// A sharpening strength.
    Sharpen(Sharpen),
}

/// What a turn or flip did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Oriented {
    /// These many scans were turned.
    Scans(usize),
    /// No scan is shown: the preview and the next scans are turned instead.
    Preview,
}

/// One line of the card list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// The line between two groups.
    Separator,
    /// A card.
    Card(CardRow),
}

/// What a card shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardRow {
    /// Its key.
    pub key: CardKey,
    /// Its caption.
    pub name: String,
    /// Its tooltip.
    pub tip: String,
    /// Its check box.
    pub ticked: bool,
    /// Shown in the middle (a thicker frame).
    pub selected: bool,
    /// Not saved since it changed (an italic caption).
    pub unsaved: bool,
    /// For a mother: a full scan (its + cuts at once) rather than a prescan (its + asks dpi).
    pub full: bool,
}

/// The scans and groups as they were at one moment, for Undo / Redo.
#[derive(Debug, Clone, Default)]
struct Snapshot {
    scans: Vec<RawScan>,
    batches: Vec<Batch>,
}

/// The scans and groups of this session, and the card list's state.
#[derive(Debug, Default)]
pub struct Session {
    /// Every scan, in list order (group by group; [`Session::follow_order`] keeps it so).
    scans: Vec<RawScan>,
    /// Every group, in order.
    batches: Vec<Batch>,
    /// The group in the preview, that Scan Crop Box works on.
    current: Option<BatchKey>,
    /// The scan shown in the middle; `None`: the preview.
    shown: Option<ScanKey>,
    /// The group listed alone; `None`: all of them.
    filter: Option<BatchKey>,
    /// The ticked cards.
    ticked: Vec<CardKey>,
    undo: Vec<(Change, Snapshot)>,
    redo: Vec<(Change, Snapshot)>,
    state: Snapshot,
    next_batch: u32,
    next_scan: u32,
}

impl Session {
    /// An empty session.
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_batch: 1,
            next_scan: 1,
            ..Self::default()
        }
    }

    // ------------------------------------------------------------------ reading

    /// Every scan, in list order.
    #[must_use]
    pub fn scans(&self) -> &[RawScan] {
        &self.scans
    }

    /// Every group, in order.
    #[must_use]
    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }

    /// A scan by its key.
    #[must_use]
    pub fn scan(&self, key: ScanKey) -> Option<&RawScan> {
        self.scans.iter().find(|s| s.key == key)
    }

    /// A group by its key.
    #[must_use]
    pub fn batch(&self, key: BatchKey) -> Option<&Batch> {
        self.batches.iter().find(|b| b.key == key)
    }

    /// The group in the preview.
    #[must_use]
    pub fn current(&self) -> Option<&Batch> {
        self.current.and_then(|k| self.batch(k))
    }

    /// The scan shown in the middle, if any (otherwise the preview is).
    #[must_use]
    pub fn shown(&self) -> Option<&RawScan> {
        self.shown.and_then(|k| self.scan(k))
    }

    /// The group listed alone, if one is.
    #[must_use]
    pub fn filter(&self) -> Option<BatchKey> {
        self.filter
    }

    /// Whether the list holds anything at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.scans.is_empty() && self.batches.is_empty()
    }

    /// The scans not saved since they changed.
    #[must_use]
    pub fn unsaved(&self) -> Vec<ScanKey> {
        self.scans
            .iter()
            .filter(|s| !s.saved)
            .map(|s| s.key)
            .collect()
    }

    /// The card shown in the middle: the shown scan, else the group in the preview.
    #[must_use]
    pub fn selected_card(&self) -> Option<CardKey> {
        self.shown
            .map(CardKey::Scan)
            .or(self.current.map(CardKey::Batch))
    }

    fn has_card(&self, key: CardKey) -> bool {
        match key {
            CardKey::Batch(b) => self.batch(b).is_some(),
            CardKey::Scan(s) => self.scan(s).is_some(),
        }
    }

    /// Each group with its scans in order (mother first), then the scans without a group.
    fn groups(&self) -> Vec<(Option<BatchKey>, Vec<CardKey>)> {
        let mut out: Vec<(Option<BatchKey>, Vec<CardKey>)> = self
            .batches
            .iter()
            .map(|b| {
                let mut cards = vec![CardKey::Batch(b.key)];
                cards.extend(
                    self.scans
                        .iter()
                        .filter(|s| s.batch == Some(b.key))
                        .map(|s| CardKey::Scan(s.key)),
                );
                (Some(b.key), cards)
            })
            .collect();
        let loose: Vec<CardKey> = self
            .scans
            .iter()
            .filter(|s| s.batch.is_none_or(|b| self.batch(b).is_none()))
            .map(|s| CardKey::Scan(s.key))
            .collect();
        if !loose.is_empty() {
            out.push((None, loose));
        }
        out
    }

    /// Every card listed now (all groups, or the one chosen on top), mothers too, in order.
    #[must_use]
    pub fn listed(&self) -> Vec<CardKey> {
        self.groups()
            .into_iter()
            .filter(|(group, _)| self.filter.is_none() || *group == self.filter)
            .flat_map(|(_, cards)| cards)
            .collect()
    }

    /// The listed cards with a tick, in order.
    #[must_use]
    pub fn ticked(&self) -> Vec<CardKey> {
        self.listed()
            .into_iter()
            .filter(|k| self.ticked.contains(k))
            .collect()
    }

    /// The ticked cards in list order; when none is ticked, every listed card.
    #[must_use]
    pub fn selected_keys(&self) -> Vec<CardKey> {
        let ticked = self.ticked();
        if ticked.is_empty() {
            self.listed()
        } else {
            ticked
        }
    }

    /// The lines of the card list: the listed groups, a separator between them.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        let selected = self.selected_card();
        let mut rows = Vec::new();
        for (n, (_, cards)) in self
            .groups()
            .into_iter()
            .filter(|(group, _)| self.filter.is_none() || *group == self.filter)
            .enumerate()
        {
            if n > 0 {
                rows.push(Row::Separator);
            }
            for key in cards {
                let ticked = self.ticked.contains(&key);
                let row = match key {
                    CardKey::Batch(b) => self.batch(b).map(|batch| CardRow {
                        key,
                        name: batch.caption(),
                        tip: batch.tip(),
                        ticked,
                        selected: selected == Some(key),
                        unsaved: false,
                        full: batch.full,
                    }),
                    CardKey::Scan(s) => self.scan(s).map(|scan| {
                        let (w, h) = scan.finished_size();
                        CardRow {
                            key,
                            name: scan.name.clone(),
                            tip: format!("{}\n{w} x {h} pixels", scan.name),
                            ticked,
                            selected: selected == Some(key),
                            unsaved: !scan.saved,
                            full: false,
                        }
                    }),
                };
                if let Some(row) = row {
                    rows.push(Row::Card(row));
                }
            }
        }
        rows
    }

    /// The group drop-down's lines: "No prescan yet", or "All groups" and each group.
    #[must_use]
    pub fn filter_items(&self) -> Vec<String> {
        if self.batches.is_empty() {
            return vec!["No prescan yet".to_owned()];
        }
        std::iter::once("All groups".to_owned())
            .chain(self.batches.iter().map(Batch::caption))
            .collect()
    }

    /// The drop-down line now chosen.
    #[must_use]
    pub fn filter_index(&self) -> usize {
        self.filter
            .and_then(|f| self.batches.iter().position(|b| b.key == f))
            .map_or(0, |i| i + 1)
    }

    /// Whether Undo / Redo has a step, and what it is.
    #[must_use]
    pub fn undo_step(&self) -> Option<Change> {
        self.undo.last().map(|(c, _)| *c)
    }

    /// See [`Session::undo_step`].
    #[must_use]
    pub fn redo_step(&self) -> Option<Change> {
        self.redo.last().map(|(c, _)| *c)
    }

    /// The scan names already taken.
    fn names(&self) -> Vec<&str> {
        self.scans.iter().map(|s| s.name.as_str()).collect()
    }

    // ----------------------------------------------------------------- changing

    /// A new group from a prescan or full scan; it becomes the one in the preview and its card
    /// the selected one. With one group listed on top, the new one is listed.
    pub fn add_batch(
        &mut self,
        image: Picture,
        info: PreviewInfo,
        full: bool,
        when: Timestamp,
        preview_adjust: &Adjustments,
    ) -> BatchKey {
        let key = BatchKey(self.next_batch);
        self.next_batch = self.next_batch.saturating_add(1);
        let small = Arc::new(shrink(&image, DISPLAY_MAX));
        let thumb = Arc::new(card_picture(&small, preview_adjust, THUMB));
        self.batches.push(Batch {
            key,
            image: Arc::new(image),
            small,
            info,
            full,
            when,
            thumb,
        });
        if self.filter.is_some() {
            self.filter = Some(key);
        }
        self.current = Some(key);
        self.shown = None;
        self.changed(if full {
            Change::FullScan
        } else {
            Change::Prescan
        });
        key
    }

    /// A new scan, last of its group (or last of all, without one); it becomes the shown one.
    #[allow(clippy::too_many_arguments)]
    pub fn add_scan(
        &mut self,
        image: Picture,
        dpi: f64,
        name: &str,
        scanner: &str,
        settings: ScanSettings,
        batch: Option<BatchKey>,
        saved: bool,
    ) -> ScanKey {
        let key = ScanKey(self.next_scan);
        self.next_scan = self.next_scan.saturating_add(1);
        let batch = batch.filter(|b| self.batch(*b).is_some());
        let name = unique_name(name, &self.names());
        let small = Arc::new(shrink(&image, DISPLAY_MAX));
        let mut scan = RawScan {
            key,
            name,
            image: Arc::new(image),
            small,
            dpi,
            scanner: scanner.to_owned(),
            settings,
            saved,
            rulers: Vec::new(),
            batch,
            thumb: Arc::new(Picture::filled(1, 1, ColorSpace::Gray, &[255])),
        };
        scan.refresh_thumb();
        let after = self.scans.iter().rposition(|s| s.batch == batch);
        let at = after.map_or(self.scans.len(), |i| i + 1);
        self.scans.insert(at, scan);
        self.follow_order();
        self.shown = Some(key);
        if let Some(b) = batch {
            self.current = Some(b);
        }
        self.changed(if saved {
            Change::AddPicture
        } else {
            Change::AddScan
        });
        key
    }

    /// Shows a card in the middle; a click with Ctrl also ticks or unticks it (the
    /// `SessionPanel`'s `_clicked`). A mother shows its group as the preview.
    pub fn click(&mut self, key: CardKey, ctrl: bool) {
        if !self.has_card(key) {
            return;
        }
        if ctrl {
            self.toggle_tick(key);
        }
        self.show(key);
    }

    /// Shows a card in the middle without touching its tick.
    pub fn show(&mut self, key: CardKey) {
        match key {
            CardKey::Batch(b) if self.batch(b).is_some() => {
                self.current = Some(b);
                self.shown = None;
            }
            CardKey::Scan(s) => {
                if let Some(batch) = self.scan(s).map(|scan| scan.batch) {
                    self.shown = Some(s);
                    if let Some(b) = batch.filter(|b| self.batch(*b).is_some()) {
                        self.current = Some(b);
                    }
                }
            }
            CardKey::Batch(_) => {}
        }
    }

    /// The preview in the middle (View > Show Preview).
    pub fn show_preview(&mut self) {
        self.shown = None;
    }

    /// Ticks or unticks a card.
    pub fn toggle_tick(&mut self, key: CardKey) {
        if let Some(i) = self.ticked.iter().position(|k| *k == key) {
            self.ticked.remove(i);
        } else if self.has_card(key) {
            self.ticked.push(key);
        }
    }

    /// Ticks or unticks a card.
    pub fn set_tick(&mut self, key: CardKey, on: bool) {
        if self.ticked.contains(&key) != on {
            self.toggle_tick(key);
        }
    }

    /// Ticks every listed card, mothers too.
    pub fn select_all(&mut self) {
        self.ticked = self.listed();
    }

    /// Unticks every card.
    pub fn select_none(&mut self) {
        self.ticked.clear();
    }

    /// Lists one group only, or all of them (`None`); ticks outside the new list are dropped.
    /// A group chosen alone becomes the preview.
    pub fn set_filter(&mut self, key: Option<BatchKey>) {
        self.filter = key.filter(|k| self.batch(*k).is_some());
        let listed = self.listed();
        self.ticked.retain(|k| listed.contains(k));
        if let Some(k) = self.filter {
            self.show(CardKey::Batch(k));
        }
    }

    /// Chooses the drop-down's line `index` (see [`Session::filter_items`]).
    pub fn choose_filter(&mut self, index: usize) {
        let key = index
            .checked_sub(1)
            .and_then(|i| self.batches.get(i))
            .map(|b| b.key);
        self.set_filter(key);
    }

    /// Puts a scan at `index` among the scans of its group; `true` when it moved.
    pub fn move_scan(&mut self, key: ScanKey, index: usize) -> bool {
        let Some(batch) = self.scan(key).map(|s| s.batch) else {
            return false;
        };
        let mut siblings: Vec<ScanKey> = self
            .scans
            .iter()
            .filter(|s| s.batch == batch)
            .map(|s| s.key)
            .collect();
        let Some(from) = siblings.iter().position(|k| *k == key) else {
            return false;
        };
        let to = index.min(siblings.len().saturating_sub(1));
        if from == to {
            return false;
        }
        siblings.remove(from);
        siblings.insert(to, key);
        let mut order = siblings.into_iter();
        let mut moved: Vec<RawScan> = Vec::with_capacity(self.scans.len());
        let old = std::mem::take(&mut self.scans);
        let mut pool = old.clone();
        for s in &old {
            if s.batch == batch {
                if let Some(next) = order.next()
                    && let Some(i) = pool.iter().position(|p| p.key == next)
                {
                    moved.push(pool.swap_remove(i));
                }
            } else if let Some(i) = pool.iter().position(|p| p.key == s.key) {
                moved.push(pool.swap_remove(i));
            }
        }
        self.scans = moved;
        self.changed(Change::MoveScan);
        true
    }

    /// The scans of a group, in order, among which a dragged card is placed.
    #[must_use]
    pub fn siblings(&self, key: ScanKey) -> Vec<ScanKey> {
        let Some(batch) = self.scan(key).map(|s| s.batch) else {
            return Vec::new();
        };
        self.scans
            .iter()
            .filter(|s| s.batch == batch)
            .map(|s| s.key)
            .collect()
    }

    /// Removes one scan at once (Undo brings it back).
    pub fn remove_scan(&mut self, key: ScanKey) {
        if self.scan(key).is_none() {
            return;
        }
        self.scans.retain(|s| s.key != key);
        self.forget(&[CardKey::Scan(key)]);
        self.changed(Change::RemoveScan);
    }

    /// The number of scans a group would take with it.
    #[must_use]
    pub fn children(&self, key: BatchKey) -> usize {
        self.scans.iter().filter(|s| s.batch == Some(key)).count()
    }

    /// Removes a group with all of its scans.
    pub fn remove_batch(&mut self, key: BatchKey) {
        if self.batch(key).is_none() {
            return;
        }
        let gone: Vec<CardKey> = std::iter::once(CardKey::Batch(key))
            .chain(
                self.scans
                    .iter()
                    .filter(|s| s.batch == Some(key))
                    .map(|s| CardKey::Scan(s.key)),
            )
            .collect();
        self.batches.retain(|b| b.key != key);
        self.scans.retain(|s| s.batch != Some(key));
        self.forget(&gone);
        self.changed(Change::RemoveGroup);
    }

    /// What deleting the ticked cards takes: `(scans, of them not saved)`; a ticked mother
    /// goes with its scans. `None` when nothing is ticked.
    #[must_use]
    pub fn delete_plan(&self) -> Option<(usize, usize)> {
        let ticked = self.ticked();
        if ticked.is_empty() {
            return None;
        }
        let gone = self.deleted_scans(&ticked);
        let unsaved = gone
            .iter()
            .filter(|k| self.scan(**k).is_some_and(|s| !s.saved))
            .count();
        Some((gone.len(), unsaved))
    }

    fn deleted_scans(&self, ticked: &[CardKey]) -> Vec<ScanKey> {
        self.scans
            .iter()
            .filter(|s| {
                ticked.contains(&CardKey::Scan(s.key))
                    || s.batch.is_some_and(|b| ticked.contains(&CardKey::Batch(b)))
            })
            .map(|s| s.key)
            .collect()
    }

    /// Deletes the ticked cards; a ticked mother goes with its scans.
    pub fn delete_selected(&mut self) {
        let ticked = self.ticked();
        if ticked.is_empty() {
            return;
        }
        let scans = self.deleted_scans(&ticked);
        let mothers: Vec<BatchKey> = ticked
            .iter()
            .filter_map(|k| match k {
                CardKey::Batch(b) => Some(*b),
                CardKey::Scan(_) => None,
            })
            .collect();
        self.scans.retain(|s| !scans.contains(&s.key));
        self.batches.retain(|b| !mothers.contains(&b.key));
        let gone: Vec<CardKey> = mothers
            .iter()
            .map(|b| CardKey::Batch(*b))
            .chain(scans.iter().map(|s| CardKey::Scan(*s)))
            .collect();
        self.forget(&gone);
        self.changed(Change::Delete);
    }

    /// Drops removed cards from the ticks, the filter, the preview and the view.
    fn forget(&mut self, gone: &[CardKey]) {
        self.ticked.retain(|k| !gone.contains(k));
        if self
            .filter
            .is_some_and(|f| gone.contains(&CardKey::Batch(f)))
        {
            self.filter = None;
        }
        if self
            .current
            .is_some_and(|c| gone.contains(&CardKey::Batch(c)))
        {
            self.current = self.batches.last().map(|b| b.key);
        }
        if self.shown.is_some_and(|s| gone.contains(&CardKey::Scan(s))) {
            self.shown = None;
        }
    }

    /// Empties the list (File > Close): no scans, no groups, nothing to undo.
    pub fn close(&mut self) {
        let next_batch = self.next_batch;
        let next_scan = self.next_scan;
        *self = Self::new();
        self.next_batch = next_batch;
        self.next_scan = next_scan;
    }

    /// The scans a turn, a flip or a Filter change goes to: the ticked ones, else the shown
    /// one (none: only new scans).
    #[must_use]
    pub fn targets(&self) -> Vec<ScanKey> {
        let ticked: Vec<ScanKey> = self
            .ticked()
            .into_iter()
            .filter_map(|k| match k {
                CardKey::Scan(s) => Some(s),
                CardKey::Batch(_) => None,
            })
            .collect();
        if ticked.is_empty() {
            self.shown.into_iter().collect()
        } else {
            ticked
        }
    }

    /// Turns or flips the ticked scans (or the one shown) right away, their rulers with them;
    /// with no scan shown, nothing changes here and the caller turns the preview.
    pub fn orient(&mut self, turn: Turn) -> Oriented {
        if self.shown.is_none() {
            return Oriented::Preview;
        }
        let keys = self.targets();
        for scan in self.scans.iter_mut().filter(|s| keys.contains(&s.key)) {
            let adj = scan.settings.adjust;
            let (w, h) = scan.finished_size();
            let (rotation, mirror) = oriented(turn, adj.rotation, adj.mirror);
            // a mirror turns a fine turn back
            let angle = if matches!(turn, Turn::Flip | Turn::FlipDown) {
                -adj.angle
            } else {
                adj.angle
            };
            scan.settings.adjust = Adjustments {
                rotation,
                mirror,
                angle,
                ..adj
            };
            scan.rulers = scan
                .rulers
                .iter()
                .map(|r| r.turned(turn, f64::from(w), f64::from(h)))
                .collect();
            scan.saved = false;
            scan.refresh_thumb();
        }
        self.changed(Change::Turn(turn));
        Oriented::Scans(keys.len())
    }

    /// Gives one Filter setting to the ticked scans (or the one shown): only the setting that
    /// was changed (`AGENTS.md` değişmez 4). Returns how many scans changed.
    pub fn apply_filter(&mut self, change: FilterChange) -> usize {
        let keys = self.targets();
        let mut changed = 0;
        for scan in self.scans.iter_mut().filter(|s| keys.contains(&s.key)) {
            let adj = scan.settings.adjust;
            let new = match change {
                FilterChange::Descreen(on) => Adjustments {
                    descreen: on,
                    ..adj
                },
                FilterChange::Sharpen(sharpen) => Adjustments { sharpen, ..adj },
            };
            if new == adj {
                continue;
            }
            scan.settings.adjust = new;
            scan.saved = false;
            scan.refresh_thumb();
            changed += 1;
        }
        if changed > 0 {
            self.changed(Change::Filter);
        }
        changed
    }

    /// Changes one scan (a ruler, a fine turn, a resize) and records it for Undo.
    pub fn edit_scan(&mut self, key: ScanKey, change: Change, edit: impl FnOnce(&mut RawScan)) {
        let Some(scan) = self.scans.iter_mut().find(|s| s.key == key) else {
            return;
        };
        edit(scan);
        scan.saved = false;
        scan.refresh_thumb();
        self.changed(change);
    }

    /// Turns a scan by `angle` degrees clockwise in all (0: straight again); its rulers turn with
    /// it (ScanIt's own `set_scan_angle`). Returns whether it changed.
    pub fn set_angle(&mut self, key: ScanKey, angle: f64) -> bool {
        let angle = (normal_angle(angle) * 10_000.0).round() / 10_000.0;
        let Some(scan) = self.scan(key) else {
            return false;
        };
        let old = scan.settings.adjust.angle;
        if !angle.is_finite() || angle == old {
            return false;
        }
        let (w, h) = scan.straight_size();
        self.edit_scan(key, Change::Straighten, |scan| {
            let map = reangled(w, h, old, angle);
            scan.rulers = scan.rulers.iter().map(|r| r.mapped(&map)).collect();
            scan.settings.adjust.angle = angle;
        });
        true
    }

    /// Scales a scan's pixels by `k` (its resolution stays); its rulers go with them (ScanIt's
    /// own `scale_scan`). Refused when the result would be empty or larger than
    /// [`MAX_PIXELS`].
    pub fn scale_scan(&mut self, key: ScanKey, k: f64) -> bool {
        let Some(scan) = self.scan(key) else {
            return false;
        };
        let w = (f64::from(scan.image.width) * k).round();
        let h = (f64::from(scan.image.height) * k).round();
        if !k.is_finite() || k <= 0.0 || w < 1.0 || h < 1.0 || w * h > MAX_PIXELS as f64 {
            return false;
        }
        let image = scanplus_raster::resized_lanczos(&scan.image, w as u32, h as u32);
        self.edit_scan(key, Change::ResizePicture, |scan| {
            scan.small = Arc::new(shrink(&image, DISPLAY_MAX));
            scan.image = Arc::new(image);
            scan.rulers = scan.rulers.iter().map(|r| r.scaled(k)).collect();
        });
        true
    }

    /// Gives every group's card the corrections of the preview again.
    pub fn refresh_batch_thumbs(&mut self, preview_adjust: &Adjustments) {
        for batch in &mut self.batches {
            batch.thumb = Arc::new(card_picture(&batch.small, preview_adjust, THUMB));
        }
    }

    /// Marks scans saved, in the list and in the state Undo goes back to.
    pub fn mark_saved(&mut self, keys: &[ScanKey]) {
        for scan in self.scans.iter_mut().filter(|s| keys.contains(&s.key)) {
            scan.saved = true;
        }
        for scan in self
            .state
            .scans
            .iter_mut()
            .filter(|s| keys.contains(&s.key))
        {
            scan.saved = true;
        }
    }

    /// Keeps the scans in the order of the list, group by group: Save and Print use it.
    fn follow_order(&mut self) {
        let order: Vec<ScanKey> = self
            .groups()
            .into_iter()
            .flat_map(|(_, cards)| cards)
            .filter_map(|k| match k {
                CardKey::Scan(s) => Some(s),
                CardKey::Batch(_) => None,
            })
            .collect();
        self.scans
            .sort_by_key(|s| order.iter().position(|k| *k == s.key).unwrap_or(usize::MAX));
    }

    // -------------------------------------------------------------- undo, redo

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            scans: self.scans.clone(),
            batches: self.batches.clone(),
        }
    }

    /// The scans were changed (`what`): it can be undone.
    fn changed(&mut self, what: Change) {
        let now = self.snapshot();
        let before = std::mem::replace(&mut self.state, now);
        self.undo.push((what, before));
        if self.undo.len() > UNDO_STEPS {
            let extra = self.undo.len() - UNDO_STEPS;
            self.undo.drain(..extra);
        }
        self.redo.clear();
    }

    /// Takes back the last change; returns it.
    pub fn undo(&mut self) -> Option<Change> {
        let (what, state) = self.undo.pop()?;
        let now = std::mem::replace(&mut self.state, state);
        self.redo.push((what, now));
        self.restore();
        Some(what)
    }

    /// Does the change taken back again; returns it.
    pub fn redo(&mut self) -> Option<Change> {
        let (what, state) = self.redo.pop()?;
        let now = std::mem::replace(&mut self.state, state);
        self.undo.push((what, now));
        self.restore();
        Some(what)
    }

    /// Puts back the scans and groups of [`Session::state`]: their list, order, turns, rulers
    /// and sizes; ticks, the preview and the view stay where they can.
    fn restore(&mut self) {
        self.scans = self.state.scans.clone();
        self.batches = self.state.batches.clone();
        let ticked = std::mem::take(&mut self.ticked);
        self.ticked = ticked.into_iter().filter(|k| self.has_card(*k)).collect();
        if self.filter.is_some_and(|f| self.batch(f).is_none()) {
            self.filter = None;
        }
        if self.current.is_none_or(|c| self.batch(c).is_none()) {
            self.current = self.batches.last().map(|b| b.key);
        }
        if self.shown.is_some_and(|s| self.scan(s).is_none()) {
            self.shown = None;
        }
        self.follow_order();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when(second: u32) -> Timestamp {
        Timestamp {
            year: 2026,
            month: 10,
            day: 26,
            hour: 13,
            minute: 54,
            second,
        }
    }

    fn info() -> PreviewInfo {
        PreviewInfo {
            dpi: 75,
            mode: ColorMode::Color,
            source: Source::Flatbed,
        }
    }

    fn pic(w: u32, h: u32) -> Picture {
        Picture::filled(w, h, ColorSpace::Rgb, &[200, 100, 50])
    }

    fn batch(s: &mut Session, full: bool) -> BatchKey {
        s.add_batch(pic(40, 50), info(), full, when(1), &Adjustments::default())
    }

    fn scan(s: &mut Session, b: Option<BatchKey>, name: &str) -> ScanKey {
        s.add_scan(
            pic(10, 20),
            300.0,
            name,
            "Demo",
            ScanSettings::default(),
            b,
            false,
        )
    }

    fn names(s: &Session) -> Vec<String> {
        s.rows()
            .into_iter()
            .map(|r| match r {
                Row::Separator => "--".to_owned(),
                Row::Card(c) => c.name,
            })
            .collect()
    }

    #[test]
    fn groups_list_their_mother_then_their_scans_and_loose_scans_come_last() {
        let mut s = Session::new();
        let b1 = batch(&mut s, true);
        let b2 = batch(&mut s, false);
        scan(&mut s, Some(b1), "a");
        scan(&mut s, None, "loose");
        scan(&mut s, Some(b2), "c");
        scan(&mut s, Some(b1), "b");
        assert_eq!(
            names(&s),
            [
                "1. Full scan 75 dpi",
                "a",
                "b",
                "--",
                "2. Prescan 75 dpi",
                "c",
                "--",
                "loose"
            ]
        );
        // the scans themselves follow the list's order (Save and Print use it)
        let order: Vec<&str> = s.scans().iter().map(|x| x.name.as_str()).collect();
        assert_eq!(order, ["a", "b", "c", "loose"]);
    }

    #[test]
    fn a_new_scan_is_shown_and_its_group_becomes_the_preview() {
        let mut s = Session::new();
        let b1 = batch(&mut s, true);
        let _b2 = batch(&mut s, true);
        let k = scan(&mut s, Some(b1), "a");
        assert_eq!(s.shown().map(|x| x.key), Some(k));
        assert_eq!(s.current().map(|b| b.key), Some(b1));
        assert_eq!(s.selected_card(), Some(CardKey::Scan(k)));
        s.click(CardKey::Batch(b1), false);
        assert!(s.shown().is_none());
        assert_eq!(s.selected_card(), Some(CardKey::Batch(b1)));
    }

    #[test]
    fn two_scans_in_one_second_get_different_names() {
        let mut s = Session::new();
        scan(&mut s, None, "2026_10_26-13_54.01");
        scan(&mut s, None, "2026_10_26-13_54.01");
        scan(&mut s, None, "2026_10_26-13_54.01");
        let n: Vec<&str> = s.scans().iter().map(|x| x.name.as_str()).collect();
        assert_eq!(
            n,
            [
                "2026_10_26-13_54.01",
                "2026_10_26-13_54.01-2",
                "2026_10_26-13_54.01-3"
            ]
        );
    }

    #[test]
    fn filter_lists_one_group_and_drops_ticks_outside_it() {
        let mut s = Session::new();
        let b1 = batch(&mut s, true);
        let b2 = batch(&mut s, true);
        let a = scan(&mut s, Some(b1), "a");
        let c = scan(&mut s, Some(b2), "c");
        s.select_all();
        assert_eq!(s.ticked().len(), 4);
        assert_eq!(s.filter_items().len(), 3);
        s.choose_filter(2);
        assert_eq!(s.filter(), Some(b2));
        assert_eq!(s.filter_index(), 2);
        assert_eq!(
            s.listed(),
            [CardKey::Batch(b2), CardKey::Scan(c)],
            "only the chosen group is listed"
        );
        assert!(!s.ticked().contains(&CardKey::Scan(a)));
        // a new group while one is listed alone: the new one is listed
        let b3 = batch(&mut s, false);
        assert_eq!(s.filter(), Some(b3));
        s.choose_filter(0);
        assert_eq!(s.filter(), None);
    }

    #[test]
    fn selected_keys_are_the_ticked_ones_or_everything_listed() {
        let mut s = Session::new();
        let b = batch(&mut s, true);
        let a = scan(&mut s, Some(b), "a");
        let c = scan(&mut s, Some(b), "c");
        assert_eq!(s.selected_keys().len(), 3);
        s.click(CardKey::Scan(c), true);
        s.click(CardKey::Scan(a), true);
        // in list order, not in the order ticked
        assert_eq!(s.selected_keys(), [CardKey::Scan(a), CardKey::Scan(c)]);
        s.select_none();
        assert!(s.ticked().is_empty());
    }

    #[test]
    fn a_scan_moves_only_among_the_scans_of_its_group() {
        let mut s = Session::new();
        let b1 = batch(&mut s, true);
        let b2 = batch(&mut s, true);
        let a = scan(&mut s, Some(b1), "a");
        scan(&mut s, Some(b1), "b");
        scan(&mut s, Some(b2), "x");
        scan(&mut s, Some(b1), "c");
        assert!(s.move_scan(a, 99));
        let order: Vec<&str> = s.scans().iter().map(|x| x.name.as_str()).collect();
        assert_eq!(order, ["b", "c", "a", "x"]);
        assert!(!s.move_scan(a, 2), "already there");
        assert_eq!(s.undo_step(), Some(Change::MoveScan));
        s.undo();
        let order: Vec<&str> = s.scans().iter().map(|x| x.name.as_str()).collect();
        assert_eq!(order, ["a", "b", "c", "x"]);
    }

    #[test]
    fn removing_a_group_takes_its_scans_and_undo_brings_them_back() {
        let mut s = Session::new();
        let b1 = batch(&mut s, true);
        let b2 = batch(&mut s, true);
        scan(&mut s, Some(b1), "a");
        scan(&mut s, Some(b1), "b");
        assert_eq!(s.children(b1), 2);
        s.remove_batch(b1);
        assert_eq!(s.batches().len(), 1);
        assert!(s.scans().is_empty());
        assert_eq!(s.current().map(|b| b.key), Some(b2));
        assert_eq!(s.undo(), Some(Change::RemoveGroup));
        assert_eq!(s.batches().len(), 2);
        assert_eq!(s.scans().len(), 2);
        assert_eq!(s.redo(), Some(Change::RemoveGroup));
        assert!(s.scans().is_empty());
    }

    #[test]
    fn deleting_a_ticked_mother_takes_its_scans() {
        let mut s = Session::new();
        let b1 = batch(&mut s, true);
        let b2 = batch(&mut s, true);
        scan(&mut s, Some(b1), "a");
        let x = scan(&mut s, Some(b2), "x");
        assert_eq!(s.delete_plan(), None);
        s.set_tick(CardKey::Batch(b1), true);
        assert_eq!(s.delete_plan(), Some((1, 1)));
        s.delete_selected();
        assert_eq!(s.scans().len(), 1);
        assert_eq!(s.scans()[0].key, x);
        assert!(s.ticked().is_empty());
    }

    #[test]
    fn turning_changes_the_targets_and_marks_them_unsaved() {
        let mut s = Session::new();
        let b = batch(&mut s, true);
        let a = scan(&mut s, Some(b), "a");
        let c = scan(&mut s, Some(b), "c");
        s.mark_saved(&[a, c]);
        s.click(CardKey::Batch(b), false);
        assert_eq!(s.orient(Turn::Right), Oriented::Preview);
        s.click(CardKey::Scan(c), false);
        assert_eq!(s.orient(Turn::Right), Oriented::Scans(1));
        let turned = s.scan(c).unwrap();
        assert_eq!(turned.settings.adjust.rotation, Rotation::Right);
        assert_eq!(turned.finished_size(), (20, 10));
        assert!(!turned.saved);
        assert!(s.scan(a).unwrap().saved);
        // ticked scans win over the shown one
        s.set_tick(CardKey::Scan(a), true);
        s.orient(Turn::Flip);
        assert!(s.scan(a).unwrap().settings.adjust.mirror);
        assert!(!s.scan(c).unwrap().settings.adjust.mirror);
        assert_eq!(s.undo(), Some(Change::Turn(Turn::Flip)));
        assert!(!s.scan(a).unwrap().settings.adjust.mirror);
    }

    #[test]
    fn filter_goes_only_to_the_targets_and_only_when_it_differs() {
        let mut s = Session::new();
        let a = scan(&mut s, None, "a");
        let c = scan(&mut s, None, "c");
        assert_eq!(s.apply_filter(FilterChange::Descreen(true)), 1);
        assert!(s.scan(c).unwrap().settings.adjust.descreen);
        assert!(!s.scan(a).unwrap().settings.adjust.descreen);
        assert_eq!(s.apply_filter(FilterChange::Descreen(true)), 0);
        s.show_preview();
        assert_eq!(s.apply_filter(FilterChange::Sharpen(Sharpen::Strong)), 0);
    }

    #[test]
    fn saving_marks_the_undo_state_saved_too() {
        let mut s = Session::new();
        let a = scan(&mut s, None, "a");
        s.mark_saved(&[a]);
        s.orient(Turn::Right);
        assert!(!s.scan(a).unwrap().saved);
        // undoing the turn goes back to the state that was saved
        s.undo();
        assert!(s.scan(a).unwrap().saved);
    }

    #[test]
    fn undo_keeps_at_most_its_limit_and_close_forgets_everything() {
        let mut s = Session::new();
        let a = scan(&mut s, None, "a");
        for _ in 0..(UNDO_STEPS + 10) {
            s.orient(Turn::Right);
        }
        assert_eq!(s.undo.len(), UNDO_STEPS);
        s.close();
        assert!(s.is_empty());
        assert!(s.undo_step().is_none());
        // keys are not reused after Close
        let b = scan(&mut s, None, "b");
        assert_ne!(a, b);
    }

    #[test]
    fn straightening_turns_the_rulers_and_undo_takes_it_back() {
        let mut s = Session::new();
        let a = scan(&mut s, None, "a");
        s.edit_scan(a, Change::Ruler, |x| {
            x.rulers.push(Ruler::new(1.0, 1.0, 9.0, 1.0))
        });
        assert!(s.set_angle(a, 370.0));
        let turned = s.scan(a).unwrap();
        assert_eq!(turned.settings.adjust.angle, 10.0);
        assert!(turned.finished_size().0 > 10);
        assert!((turned.rulers[0].angle() - 350.0).abs() < 1e-6);
        assert!(
            !s.set_angle(a, 10.0),
            "the same angle again changes nothing"
        );
        assert_eq!(s.undo(), Some(Change::Straighten));
        assert_eq!(s.scan(a).unwrap().rulers[0], Ruler::new(1.0, 1.0, 9.0, 1.0));
    }

    #[test]
    fn resizing_scales_pixels_and_rulers_and_refuses_nonsense() {
        let mut s = Session::new();
        let a = scan(&mut s, None, "a");
        s.edit_scan(a, Change::Ruler, |x| {
            x.rulers.push(Ruler::new(0.0, 0.0, 4.0, 0.0))
        });
        assert!(s.scale_scan(a, 2.0));
        let big = s.scan(a).unwrap();
        assert_eq!((big.image.width, big.image.height), (20, 40));
        assert_eq!(big.rulers[0].x2, 8.0);
        assert!(!s.scale_scan(a, 0.0));
        assert!(!s.scale_scan(a, f64::NAN));
        assert!(!s.scale_scan(a, 1e9));
    }

    #[test]
    fn shrink_averages_and_keeps_small_pictures() {
        let p = Picture::from_bytes(4, 2, ColorSpace::Gray, vec![0, 255, 0, 255, 0, 255, 0, 255]);
        let small = shrink(&p, 2);
        assert_eq!((small.width, small.height), (2, 1));
        assert!(small.data.iter().all(|v| (127..=128).contains(v)));
        assert_eq!(shrink(&p, 10), p);
        let huge = shrink(&pic(5000, 100), DISPLAY_MAX);
        assert_eq!(huge.width, DISPLAY_MAX);
    }
}
