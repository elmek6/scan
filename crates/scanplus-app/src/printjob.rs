//! What printing decides without a printer or a window (ScanIt's own `print_dialog.py`, its
//! arithmetic in `scanplus-print`): the driver's settings as numbers, a picture turned and made
//! ready for GDI, the Print window's choices and the way they are kept. `DevMode`, `Raster` and
//! the scaling list are taken from PDF Touch+'s `printjob.rs`; [`crate::winprint`] is the
//! Windows half.

use scanplus_print::{
    PrintOptions, RangeMode, Scaling, Sheet, Subset, layout, select_pages, size_points,
};
use scanplus_raster::Picture;
use scanplus_settings::PrintSetting;

use crate::session::CardKey;
use crate::store::Store;

/// Offset of `dmFields` in a `DEVMODEW`: which of the fields below the driver has set.
const FIELDS_OFFSET: usize = 72;
/// Smallest size a `DEVMODEW` can have and still hold every field read here.
const MIN_LEN: usize = 104;

/// A `DEVMODEW` field the program reads; all are 16-bit signed numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevField {
    /// Number of copies.
    Copies,
    /// Number of copies collated.
    Collate,
}

impl DevField {
    /// The byte offset of the field (`wingdi.h`, after the 32-character device name) and the
    /// `dmFields` bit that says it is set.
    const fn place(self) -> (usize, u32) {
        match self {
            Self::Copies => (86, 0x100),
            Self::Collate => (100, 0x8000),
        }
    }
}

/// The settings a printer driver handed back, kept whole so the very same settings go back to
/// the driver when the job starts; only the common fields are looked into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevMode(Vec<u8>);

impl DevMode {
    /// The bytes of a `DEVMODEW`; `None` when they are too short to be one.
    #[must_use]
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        (bytes.len() >= MIN_LEN).then_some(Self(bytes))
    }

    /// The bytes, to be given back to the driver.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    fn fields(&self) -> u32 {
        self.0
            .get(FIELDS_OFFSET..FIELDS_OFFSET + 4)
            .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
            .map_or(0, u32::from_le_bytes)
    }

    /// A field, when the driver set it.
    #[must_use]
    pub fn get(&self, field: DevField) -> Option<i16> {
        let (at, flag) = field.place();
        if self.fields() & flag == 0 {
            return None;
        }
        let word: [u8; 2] = self.0.get(at..at + 2)?.try_into().ok()?;
        Some(i16::from_le_bytes(word))
    }
}

/// A picture ready for the printer: red, green, blue, rows packed, top row first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// Three bytes a pixel.
    pub rgb: Vec<u8>,
}

impl Raster {
    /// A picture's pixels, grey made colour.
    #[must_use]
    pub fn of(picture: &Picture) -> Self {
        let rgb = picture.to_rgb();
        Self {
            width: rgb.width as usize,
            height: rgb.height as usize,
            rgb: rgb.data,
        }
    }

    /// Turned clockwise by a multiple of 90 degrees; any other angle is no turn.
    #[must_use]
    pub fn rotated(self, degrees: i32) -> Self {
        let (width, height) = (self.width, self.height);
        let at = |x: usize, y: usize| (y * width + x) * 3;
        let turn = degrees.rem_euclid(360);
        let (new_width, new_height) = match turn {
            90 | 270 => (height, width),
            180 => (width, height),
            _ => return self,
        };
        let mut rgb = vec![255; new_width * new_height * 3];
        for y in 0..new_height {
            for x in 0..new_width {
                let (sx, sy) = match turn {
                    90 => (y, height - 1 - x),
                    180 => (width - 1 - x, height - 1 - y),
                    _ => (width - 1 - y, x),
                };
                let to = (y * new_width + x) * 3;
                if let (Some(from), Some(slot)) = (
                    self.rgb.get(at(sx, sy)..at(sx, sy) + 3),
                    rgb.get_mut(to..to + 3),
                ) {
                    slot.copy_from_slice(from);
                }
            }
        }
        Self {
            width: new_width,
            height: new_height,
            rgb,
        }
    }

    /// The pixels as GDI wants a 24-bit picture: blue, green, red, every row padded to four
    /// bytes. Rows run top down, which the caller says with a negative height.
    #[must_use]
    pub fn dib(&self) -> Vec<u8> {
        let row = self.width * 3;
        let padded = row.div_ceil(4) * 4;
        let mut out = vec![0; padded * self.height];
        for (line, packed) in out.chunks_exact_mut(padded).zip(self.rgb.chunks_exact(row)) {
            let (to, _) = line.as_chunks_mut::<3>();
            let (from, _) = packed.as_chunks::<3>();
            for ([blue, green, red], [r, g, b]) in to.iter_mut().zip(from) {
                (*blue, *green, *red) = (*b, *g, *r);
            }
        }
        out
    }
}

/// How the scans are scaled, as the Print window's list shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScaleChoice {
    /// "Fit to Paper".
    Fit,
    /// "Actual Size" (the real size of the scan).
    Actual,
    /// "Shrink to Paper": only scans that do not fit are made smaller.
    Shrink,
    /// A percentage, 1 to 1000.
    Percent(f64),
}

/// The percentages the list offers (ScanIt's own `SCALES`).
pub const PERCENTS: [f64; 15] = [
    800.0, 600.0, 400.0, 300.0, 200.0, 150.0, 125.0, 100.0, 75.0, 66.67, 50.0, 33.33, 25.0, 12.5,
    8.33,
];

impl ScaleChoice {
    /// How many lines of the list come before the percentages.
    pub const NAMED: usize = 3;

    /// Every line of the list, in order.
    #[must_use]
    pub fn all() -> Vec<Self> {
        [Self::Fit, Self::Actual, Self::Shrink]
            .into_iter()
            .chain(PERCENTS.iter().map(|p| Self::Percent(*p)))
            .collect()
    }

    /// The lines of the Print window's list: [`ScaleChoice::all`], then "Custom percentage",
    /// where any percentage is typed (ScanIt's list can be typed into).
    #[must_use]
    pub fn list_labels() -> Vec<String> {
        Self::all()
            .into_iter()
            .map(Self::label)
            .chain(std::iter::once("Custom percentage".to_owned()))
            .collect()
    }

    /// The line of the list that shows this choice: a percentage the list does not offer is
    /// the "Custom percentage" line.
    #[must_use]
    pub fn list_index(self) -> usize {
        let all = Self::all();
        all.iter().position(|c| *c == self).unwrap_or(all.len())
    }

    /// The choice line `index` of the list stands for; on the "Custom percentage" line, what
    /// `typed` says (100 % while it is no percentage).
    #[must_use]
    pub fn from_list(index: usize, typed: &str) -> Self {
        Self::all()
            .get(index)
            .copied()
            .unwrap_or_else(|| Self::Percent(parse_percent(typed).unwrap_or(100.0)))
    }

    /// The line's text.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Fit => "Fit to Paper".to_owned(),
            Self::Actual => "Actual Size".to_owned(),
            Self::Shrink => "Shrink to Paper".to_owned(),
            Self::Percent(value) => format!("{value}%"),
        }
    }

    /// The layout's scaling.
    #[must_use]
    pub fn scaling(self) -> Scaling {
        match self {
            Self::Fit => Scaling::Fit,
            Self::Actual => Scaling::None,
            Self::Shrink => Scaling::Shrink,
            Self::Percent(value) => Scaling::Zoom(value / 100.0),
        }
    }

    /// What is stored: ScanIt's spelling (`FIT`, `NONE`, `SHRINK`, or the number).
    #[must_use]
    pub fn stored(self) -> String {
        match self {
            Self::Fit => "FIT".to_owned(),
            Self::Actual => "NONE".to_owned(),
            Self::Shrink => "SHRINK".to_owned(),
            Self::Percent(value) => value.to_string(),
        }
    }

    /// The choice a stored text names.
    #[must_use]
    pub fn restored(text: &str) -> Option<Self> {
        match text.trim().to_ascii_uppercase().as_str() {
            "FIT" => Some(Self::Fit),
            "NONE" => Some(Self::Actual),
            "SHRINK" => Some(Self::Shrink),
            other => parse_percent(other).map(Self::Percent),
        }
    }
}

/// The Status line of the Print window for a printer's `PRINTER_INFO_2::Status` bits, as Qt's
/// `QPrinterInfo.state()` reads them on Windows and ScanIt's `STATES` names them: nothing (or
/// only waiting, power save) is "Ready", work in hand is "Printing", anything else "Error".
#[must_use]
pub fn printer_status_label(status: u32) -> &'static str {
    // PRINTER_STATUS_WAITING, PRINTER_STATUS_POWER_SAVE
    const IDLE: u32 = 0x2000 | 0x0100_0000;
    // PRINTING, BUSY, INITIALIZING, IO_ACTIVE, PROCESSING, WARMING_UP
    const ACTIVE: u32 = 0x400 | 0x200 | 0x8000 | 0x100 | 0x4000 | 0x1_0000;
    if status == 0 || status & IDLE != 0 {
        "Ready"
    } else if status & ACTIVE != 0 {
        "Printing"
    } else {
        "Error"
    }
}

/// `137`, `137%` or `66,5 %` as a number, when it is a sensible scale (1 to 1000 percent).
#[must_use]
pub fn parse_percent(text: &str) -> Option<f64> {
    let text = text.trim().trim_end_matches('%').trim().replace(',', ".");
    let value: f64 = text.parse().ok()?;
    (value.is_finite() && (1.0..=1000.0).contains(&value)).then_some(value)
}

/// The resolutions a scan can be printed at instead of its own (ScanIt's own `RESOLUTIONS`).
pub const RESOLUTIONS: [u32; 5] = [150, 200, 300, 400, 600];
/// The extra turns the list offers.
pub const ROTATIONS: [i32; 4] = [0, 90, 180, 270];

/// The name of an extra turn.
#[must_use]
pub fn rotation_label(degrees: i32) -> &'static str {
    match degrees.rem_euclid(360) {
        90 => "90\u{b0} clockwise",
        180 => "180\u{b0}",
        270 => "90\u{b0} counterclockwise",
        _ => "Normal",
    }
}

/// The name of an arrangement.
#[must_use]
pub fn arrange_label(count: usize) -> String {
    if count == 1 {
        "None".to_owned()
    } else {
        format!("{count} scans per sheet")
    }
}

/// One card to print: its name, finished size in pixels and resolution.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintPage {
    /// The card it is.
    pub key: CardKey,
    /// Its name.
    pub name: String,
    /// Finished (turned) size in pixels.
    pub pixels: (u32, u32),
    /// Its resolution.
    pub dpi: f64,
}

/// What the Print window holds (ScanIt's own `PrintDialog` controls).
#[derive(Debug, Clone, PartialEq)]
pub struct PrintForm {
    /// The printer's name.
    pub printer: String,
    /// Which scans.
    pub range_mode: RangeMode,
    /// First scan of the range, from one.
    pub first: usize,
    /// Last scan of the range.
    pub last: usize,
    /// All, odd or even scans of the range.
    pub subset: Subset,
    /// Last scan first.
    pub reverse: bool,
    /// Copies.
    pub copies: i32,
    /// Whole copies one after the other.
    pub collate: bool,
    /// How scans are scaled.
    pub scale: ScaleChoice,
    /// Scans to a sheet.
    pub per_sheet: usize,
    /// Extra clockwise turn in degrees.
    pub rotate: i32,
    /// Turn scans to suit the paper.
    pub auto_rotate: bool,
    /// Centre scans on the paper.
    pub auto_center: bool,
    /// Where the scan goes when it is not centred, in mm from the paper's corner.
    pub position_mm: (f64, f64),
    /// With Actual Size, one to a sheet: scan pixels per inch on paper; 0 is "as scanned".
    pub resolution: u32,
    /// "Scans and rulers" (true) or "Scans only".
    pub rulers: bool,
}

impl PrintForm {
    /// The window before anything is chosen: the ticked scans when some are (like Save), all
    /// otherwise; Actual Size.
    #[must_use]
    pub fn new(count: usize, ticked: bool) -> Self {
        Self {
            printer: String::new(),
            range_mode: if ticked {
                RangeMode::Ticked
            } else {
                RangeMode::All
            },
            first: 1,
            last: count.max(1),
            subset: Subset::All,
            reverse: false,
            copies: 1,
            collate: true,
            scale: ScaleChoice::Actual,
            per_sheet: 1,
            rotate: 0,
            auto_rotate: true,
            auto_center: true,
            position_mm: (0.0, 0.0),
            resolution: 0,
            rulers: true,
        }
    }

    /// Whether the resolution applies: Actual Size, one scan to a sheet.
    #[must_use]
    pub fn resolution_applies(&self) -> bool {
        self.scale == ScaleChoice::Actual && self.per_sheet == 1
    }

    /// The layout's options.
    #[must_use]
    pub fn options(&self) -> PrintOptions {
        let k = 72.0 / 25.4;
        PrintOptions {
            range_mode: self.range_mode,
            first: self.first,
            last: self.last,
            subset: self.subset,
            reverse: self.reverse,
            copies: self.copies.clamp(1, 999),
            collate: self.collate,
            scaling: self.scale.scaling(),
            per_sheet: self.per_sheet,
            rotate: self.rotate,
            auto_rotate: self.auto_rotate,
            auto_center: self.auto_center,
            position: (!self.auto_center)
                .then_some((self.position_mm.0 * k, self.position_mm.1 * k)),
            rulers: self.rulers,
        }
    }

    /// The sheets of one copy, and the scans chosen (ScanIt's own `compute_sheets`); `printable`
    /// is the paper's printable area in points.
    #[must_use]
    pub fn sheets(
        &self,
        pages: &[PrintPage],
        current: Option<usize>,
        ticked: &[usize],
        printable: (f64, f64, f64, f64),
    ) -> (Vec<Sheet>, Vec<usize>) {
        let options = self.options();
        let chosen = select_pages(pages.len(), current, ticked, options);
        let dpi = if self.resolution_applies() && self.resolution > 0 {
            Some(f64::from(self.resolution))
        } else {
            None
        };
        let sizes: Vec<(f64, f64)> = pages
            .iter()
            .map(|p| size_points(p.pixels, dpi.unwrap_or(p.dpi)))
            .collect();
        let sheets = layout(&sizes, &chosen, printable, options).unwrap_or_default();
        (sheets, chosen)
    }

    /// The form with the choices kept from last time (ScanIt's own `_restore`).
    #[must_use]
    pub fn restored(store: &Store, count: usize, ticked: bool) -> Self {
        let mut form = Self::new(count, ticked);
        if let Some(printer) = store.text(PrintSetting::Printer) {
            form.printer = printer;
        }
        let number = |key| store.text(key).and_then(|t| t.trim().parse::<i64>().ok());
        if let Some(n) = number(PrintSetting::Arrange)
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| scanplus_print::ARRANGE.contains(n))
        {
            form.per_sheet = n;
        }
        if let Some(n) = number(PrintSetting::Rotate)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| ROTATIONS.contains(n))
        {
            form.rotate = n;
        }
        if let Some(n) = number(PrintSetting::Resolution)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n == 0 || RESOLUTIONS.contains(n))
        {
            form.resolution = n;
        }
        if let Some(text) = store.text(PrintSetting::What) {
            form.rulers = matches!(text.trim().to_ascii_lowercase().as_str(), "true" | "1");
        }
        if let Some(text) = store.text(PrintSetting::Subset) {
            form.subset = match text.trim().to_ascii_uppercase().as_str() {
                "ODD" => Subset::Odd,
                "EVEN" => Subset::Even,
                _ => Subset::All,
            };
        }
        form.reverse = store.flag(PrintSetting::Reverse, form.reverse);
        form.collate = store.flag(PrintSetting::Collate, form.collate);
        form.auto_rotate = store.flag(PrintSetting::AutoRotate, form.auto_rotate);
        form.auto_center = store.flag(PrintSetting::AutoCenter, form.auto_center);
        form.position_mm = (
            store.float(PrintSetting::PositionX, 0.0).clamp(0.0, 2000.0),
            store.float(PrintSetting::PositionY, 0.0).clamp(0.0, 2000.0),
        );
        if let Some(scale) = store
            .text(PrintSetting::PageScaling)
            .and_then(|t| ScaleChoice::restored(&t))
        {
            form.scale = scale;
        }
        form
    }

    /// Keeps the choices for next time (ScanIt's own `save_settings`).
    pub fn keep(&self, store: &mut Store) {
        store.put_text(PrintSetting::Printer, &self.printer);
        store.put_text(PrintSetting::Arrange, &self.per_sheet.to_string());
        store.put_text(PrintSetting::Rotate, &self.rotate.to_string());
        store.put_text(PrintSetting::Resolution, &self.resolution.to_string());
        store.put_flag(PrintSetting::What, self.rulers);
        store.put_text(PrintSetting::PositionX, &format!("{}", self.position_mm.0));
        store.put_text(PrintSetting::PositionY, &format!("{}", self.position_mm.1));
        store.put_text(PrintSetting::PageScaling, &self.scale.stored());
        let subset = match self.subset {
            Subset::All => "ALL",
            Subset::Odd => "ODD",
            Subset::Even => "EVEN",
        };
        store.put_text(PrintSetting::Subset, subset);
        store.put_flag(PrintSetting::Reverse, self.reverse);
        store.put_flag(PrintSetting::Collate, self.collate);
        store.put_flag(PrintSetting::AutoRotate, self.auto_rotate);
        store.put_flag(PrintSetting::AutoCenter, self.auto_center);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::ScanKey;

    fn page(w: u32, h: u32) -> PrintPage {
        PrintPage {
            key: CardKey::Scan(ScanKey(1)),
            name: "a".to_owned(),
            pixels: (w, h),
            dpi: 300.0,
        }
    }

    #[test]
    fn a_raster_turns_and_pads_its_rows_for_gdi() {
        let r = Raster {
            width: 2,
            height: 1,
            rgb: vec![1, 2, 3, 4, 5, 6],
        };
        let turned = r.clone().rotated(90);
        assert_eq!((turned.width, turned.height), (1, 2));
        assert_eq!(turned.rgb, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(r.dib(), vec![3, 2, 1, 6, 5, 4, 0, 0]);
    }

    #[test]
    fn scale_choices_round_trip_and_percent_is_bounded() {
        for choice in ScaleChoice::all() {
            assert_eq!(ScaleChoice::restored(&choice.stored()), Some(choice));
        }
        assert_eq!(parse_percent("66,5 %"), Some(66.5));
        assert_eq!(parse_percent("0"), None);
        assert_eq!(parse_percent("5000"), None);
    }

    #[test]
    fn a_printer_status_reads_as_scanit_shows_it() {
        assert_eq!(printer_status_label(0), "Ready");
        assert_eq!(printer_status_label(0x0100_0000), "Ready");
        assert_eq!(printer_status_label(0x400), "Printing");
        assert_eq!(printer_status_label(0x80), "Error");
        assert_eq!(printer_status_label(0x10), "Error");
    }

    #[test]
    fn a_typed_percentage_is_the_custom_line_of_the_list() {
        let custom = ScaleChoice::list_labels().len() - 1;
        assert_eq!(ScaleChoice::Percent(137.0).list_index(), custom);
        assert_eq!(ScaleChoice::Percent(50.0).list_index(), custom - 5);
        assert_eq!(ScaleChoice::Fit.list_index(), 0);
        assert_eq!(
            ScaleChoice::from_list(custom, "137 %"),
            ScaleChoice::Percent(137.0)
        );
        assert_eq!(
            ScaleChoice::from_list(custom, "abc"),
            ScaleChoice::Percent(100.0)
        );
        assert_eq!(ScaleChoice::from_list(1, "137"), ScaleChoice::Actual);
    }

    #[test]
    fn actual_size_puts_a_scan_at_its_real_size_and_resolution_shrinks_it() {
        // 2551 px at 300 dpi = 612 pt, on an A4 printable area
        let pages = [page(2551, 3507)];
        let mut form = PrintForm::new(1, false);
        let a4 = (0.0, 0.0, 595.0, 842.0);
        let (sheets, chosen) = form.sheets(&pages, None, &[], a4);
        assert_eq!(chosen, [0]);
        let rect = sheets[0].placements[0].rect;
        assert!((rect.2 - 2551.0 * 72.0 / 300.0).abs() < 1e-6);
        form.resolution = 600;
        let (sheets, _) = form.sheets(&pages, None, &[], a4);
        assert!((sheets[0].placements[0].rect.2 - 2551.0 * 72.0 / 600.0).abs() < 1e-6);
        // more than one to a sheet: the resolution does not apply
        form.per_sheet = 2;
        assert!(!form.resolution_applies());
    }

    #[test]
    fn the_choices_are_kept_and_restored() {
        let mut store = Store::in_memory();
        let mut form = PrintForm::new(3, false);
        form.printer = "Office".to_owned();
        form.per_sheet = 4;
        form.rotate = 90;
        form.scale = ScaleChoice::Percent(66.67);
        form.rulers = false;
        form.subset = Subset::Even;
        form.auto_center = false;
        form.position_mm = (12.5, 30.0);
        form.keep(&mut store);
        let back = PrintForm::restored(&store, 3, false);
        assert_eq!(back, form);
        // ticked scans come first when there are some
        assert_eq!(
            PrintForm::restored(&store, 3, true).range_mode,
            RangeMode::Ticked
        );
    }
}
