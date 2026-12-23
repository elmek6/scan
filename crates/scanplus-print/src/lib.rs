//! Qt-free print layout adapted from PDF Touch+'s `pdftouch-print`, with ScanIt's scan selection,
//! source resolutions, and rendering pixel calculations.
//!
//! Coordinates are points on paper, with the origin at the top-left and y increasing downwards.

use std::fmt;

/// Supported scans-per-sheet arrangements.
pub const ARRANGE: [usize; 5] = [1, 2, 4, 6, 9];

/// Which scans to select for printing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RangeMode {
    /// Select every scan.
    #[default]
    All,
    /// Select only scans marked with a tick.
    Ticked,
    /// Select only the current scan.
    Current,
    /// Select the inclusive one-based range in [`PrintOptions::first`] through
    /// [`PrintOptions::last`].
    Range,
}

/// Which of the selected scans to keep, by their number in the list.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Subset {
    /// All of them.
    #[default]
    All,
    /// The odd-numbered ones.
    Odd,
    /// The even-numbered ones.
    Even,
}

/// How scans are scaled to fit the paper or their cells.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Scaling {
    /// Fit the scan inside the printable area or cell.
    Fit,
    /// Preserve the scan's real size.
    #[default]
    None,
    /// Shrink scans that do not fit, but never enlarge them.
    Shrink,
    /// Use a fixed scale, where 1.0 is 100%.
    Zoom(f64),
}

/// Print configuration independent of a printer or UI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrintOptions {
    /// Which scans to select.
    pub range_mode: RangeMode,
    /// First one-based scan when [`RangeMode::Range`] is selected.
    pub first: usize,
    /// Last one-based scan when [`RangeMode::Range`] is selected.
    pub last: usize,
    /// Which of the selected scans to keep.
    pub subset: Subset,
    /// Reverse the selected scan order.
    pub reverse: bool,
    /// Number of copies.
    pub copies: i32,
    /// Collate complete sets of sheets.
    pub collate: bool,
    /// How scans are scaled.
    pub scaling: Scaling,
    /// Number of scans per sheet.
    pub per_sheet: usize,
    /// Additional clockwise rotation in degrees.
    pub rotate: i32,
    /// Rotate scans to match their target cell when no explicit rotation is set.
    pub auto_rotate: bool,
    /// Center scans in their target cell.
    pub auto_center: bool,
    /// Optional top-left position on paper for one-up printing when not centered.
    pub position: Option<(f64, f64)>,
    /// Include measuring rulers in the printed content.
    pub rulers: bool,
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            range_mode: RangeMode::All,
            first: 1,
            last: 1,
            subset: Subset::All,
            reverse: false,
            copies: 1,
            collate: true,
            scaling: Scaling::None,
            per_sheet: 1,
            rotate: 0,
            auto_rotate: true,
            auto_center: true,
            position: None,
            rulers: true,
        }
    }
}

/// A scan's fitted rectangle, rotation, and scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Zero-based source scan index.
    pub page: usize,
    /// Rectangle `(x, y, width, height)` on paper after rotation.
    pub rect: (f64, f64, f64, f64),
    /// Clockwise rotation applied to the scan in degrees.
    pub rotation: i32,
    /// Points on paper per source point.
    pub scale: f64,
}

/// A printed sheet containing zero or more scan placements.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sheet {
    /// Scan placements in reading order.
    pub placements: Vec<Placement>,
}

/// Invalid print-layout input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutError {
    /// The scans-per-sheet arrangement is unsupported.
    UnsupportedArrange(usize),
    /// A requested scan index is absent from the sizes list.
    PageOutOfBounds {
        /// The requested zero-based scan index.
        page: usize,
        /// Number of scan sizes supplied.
        page_count: usize,
    },
    /// A scan's width or height is zero.
    ZeroPageDimension,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedArrange(count) => {
                write!(f, "unsupported scans-per-sheet arrangement: {count}")
            }
            Self::PageOutOfBounds { page, page_count } => {
                write!(f, "scan index {page} is outside {page_count} scan sizes")
            }
            Self::ZeroPageDimension => f.write_str("scan width and height must be nonzero"),
        }
    }
}

impl std::error::Error for LayoutError {}

/// Return the physical size of an image on paper at its source resolution.
pub fn size_points(pixels: (u32, u32), dpi: f64) -> (f64, f64) {
    let dpi = if dpi.is_nan() || dpi < 1.0 { 1.0 } else { dpi };
    let factor = 72.0 / dpi;
    (f64::from(pixels.0) * factor, f64::from(pixels.1) * factor)
}

/// Select zero-based scan indices in print order, before copies.
pub fn select_pages(
    count: usize,
    current: Option<usize>,
    ticked: &[usize],
    options: PrintOptions,
) -> Vec<usize> {
    let mut pages = match options.range_mode {
        RangeMode::Current => current.into_iter().collect(),
        RangeMode::Ticked => {
            let mut pages: Vec<_> = ticked
                .iter()
                .copied()
                .filter(|index| *index < count)
                .collect();
            pages.sort_unstable();
            pages
        }
        RangeMode::Range if count > 0 => {
            let first = options.first.max(1).min(count);
            let last = options.last.max(first).min(count);
            (first - 1..last).collect()
        }
        _ => (0..count).collect(),
    };
    match options.subset {
        Subset::All => {}
        Subset::Odd => pages.retain(|page| page % 2 == 0),
        Subset::Even => pages.retain(|page| page % 2 == 1),
    }
    if options.reverse {
        pages.reverse();
    }
    pages
}

/// Return the number of columns and rows for an arrangement, oriented for the printable area.
pub fn grid(
    per_sheet: usize,
    area_width: f64,
    area_height: f64,
) -> Result<(usize, usize), LayoutError> {
    let (mut columns, mut rows) = match per_sheet {
        1 => (1, 1),
        2 => (1, 2),
        4 => (2, 2),
        6 => (2, 3),
        9 => (3, 3),
        other => return Err(LayoutError::UnsupportedArrange(other)),
    };
    if area_width > area_height {
        std::mem::swap(&mut columns, &mut rows);
    }
    Ok((columns, rows))
}

/// Fit one scan into a target cell.
pub fn place(
    size: (f64, f64),
    cell: (f64, f64, f64, f64),
    options: PrintOptions,
) -> Result<(f64, f64, f64, f64, i32, f64), LayoutError> {
    let (mut width, mut height) = size;
    let mut rotation = options.rotate.rem_euclid(360);
    if rotation % 180 != 0 {
        std::mem::swap(&mut width, &mut height);
    }
    let (cell_x, cell_y, cell_width, cell_height) = cell;
    if options.auto_rotate
        && options.rotate.rem_euclid(360) == 0
        && width != height
        && cell_width != cell_height
        && (width > height) != (cell_width > cell_height)
    {
        rotation = (rotation + 90) % 360;
        std::mem::swap(&mut width, &mut height);
    }
    if width == 0.0 || height == 0.0 {
        return Err(LayoutError::ZeroPageDimension);
    }
    let fit_scale = (cell_width / width).min(cell_height / height);
    let scale = if options.per_sheet > 1 {
        fit_scale
    } else {
        match options.scaling {
            Scaling::Fit => fit_scale,
            Scaling::None => 1.0,
            Scaling::Shrink => 1.0_f64.min(fit_scale),
            Scaling::Zoom(zoom) => zoom,
        }
    };
    let placed_width = width * scale;
    let placed_height = height * scale;
    let (x, y) = if options.auto_center {
        (
            cell_x + (cell_width - placed_width) / 2.0,
            cell_y + (cell_height - placed_height) / 2.0,
        )
    } else if let Some((position_x, position_y)) =
        options.position.filter(|_| options.per_sheet == 1)
    {
        (
            position_x
                .max(cell_x.min(cell_x + cell_width - placed_width))
                .min(cell_x.max(cell_x + cell_width - placed_width)),
            position_y
                .max(cell_y.min(cell_y + cell_height - placed_height))
                .min(cell_y.max(cell_y + cell_height - placed_height)),
        )
    } else {
        (cell_x, cell_y)
    };
    Ok((x, y, placed_width, placed_height, rotation, scale))
}

/// Compute the sheets for one copy from scan sizes in points.
pub fn layout(
    sizes: &[(f64, f64)],
    pages: &[usize],
    printable: (f64, f64, f64, f64),
    options: PrintOptions,
) -> Result<Vec<Sheet>, LayoutError> {
    let (area_x, area_y, area_width, area_height) = printable;
    let (columns, rows) = grid(options.per_sheet, area_width, area_height)?;
    let cell_width = area_width / columns as f64;
    let cell_height = area_height / rows as f64;
    let mut sheets = Vec::new();
    for group in pages.chunks(options.per_sheet) {
        let mut sheet = Sheet::default();
        for (index, page) in group.iter().copied().enumerate() {
            let size = sizes
                .get(page)
                .copied()
                .ok_or(LayoutError::PageOutOfBounds {
                    page,
                    page_count: sizes.len(),
                })?;
            let column = index % columns;
            let row = index / columns;
            let (x, y, width, height, rotation, scale) = place(
                size,
                (
                    area_x + column as f64 * cell_width,
                    area_y + row as f64 * cell_height,
                    cell_width,
                    cell_height,
                ),
                options,
            )?;
            sheet.placements.push(Placement {
                page,
                rect: (x, y, width, height),
                rotation,
                scale,
            });
        }
        sheets.push(sheet);
    }
    Ok(sheets)
}

/// Expand one-copy sheets according to the copy count and collation option.
pub fn with_copies(sheets: &[Sheet], options: PrintOptions) -> Vec<Sheet> {
    let copies = options.copies.max(1) as usize;
    if options.collate {
        (0..copies).flat_map(|_| sheets.iter().cloned()).collect()
    } else {
        sheets
            .iter()
            .flat_map(|sheet| std::iter::repeat_n(sheet.clone(), copies))
            .collect()
    }
}

/// Return the scan pixel dimensions needed for a placement, before its rotation.
pub fn print_pixels(placement: Placement, pixels: (u32, u32), device_dpi: f64) -> (u32, u32) {
    let (_, _, mut width, mut height) = placement.rect;
    if placement.rotation % 180 != 0 {
        std::mem::swap(&mut width, &mut height);
    }
    let factor = device_dpi / 72.0;
    let rendered_width = python_round(width * factor);
    let rendered_height = python_round(height * factor);
    (
        pixels.0.min(rendered_width).max(1),
        pixels.1.min(rendered_height).max(1),
    )
}

fn python_round(value: f64) -> u32 {
    if !value.is_finite() {
        return u32::MAX;
    }
    value.round_ties_even().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// Format a size in points as millimetres using the Python formatter's precision.
pub fn fmt_mm(points: f64) -> String {
    let millimetres = points * 25.4 / 72.0;
    if millimetres.is_nan() {
        "nan".to_owned()
    } else if millimetres >= 100.0 {
        format!("{millimetres:.0}")
    } else {
        format!("{millimetres:.1}")
    }
}
