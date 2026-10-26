//! Pure scanning-session logic kept free of Slint, so it is tested without a window: which
//! resolution the Prescan bar scans at (ScanIt's own `show_resolutions`/`fill_prescan_menu`),
//! and the mm crop box. The box's geometry *on screen* (the fit scale, mm-to-pixel mapping)
//! lives in `ui/main.slint` instead, as plain reactive expressions: it must follow the window
//! as it is resized, which only Slint's own layout knows about from one moment to the next.

use scanplus_core::model::Rect;

/// A prescan finer than this dpi is a full scan (ScanIt's own `PRESCAN_MAX`).
pub const PRESCAN_MAX: u32 = 200;

/// What the Prescan bar's button does: a quick, low-resolution prescan of the whole bed (its
/// crop box is cut out and scanned again later, at a resolution of its own), or a full scan of
/// the whole bed at the final resolution (its crop box is just cut out, no second scan).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrescanMode {
    /// A low-resolution preview; `ScanCropBox` later scans the chosen area again.
    Preview(u32),
    /// The whole bed at the final resolution.
    Full(u32),
}

impl PrescanMode {
    /// The resolution this mode scans at.
    #[must_use]
    pub fn dpi(self) -> u32 {
        match self {
            Self::Preview(dpi) | Self::Full(dpi) => dpi,
        }
    }

    /// Whether this is a full scan rather than a preview.
    #[must_use]
    pub fn is_full(self) -> bool {
        matches!(self, Self::Full(_))
    }

    /// This mode's dpi replaced with the nearest one the scanner actually offers
    /// (preview modes are also capped at [`PRESCAN_MAX`]; ScanIt's own `_nearest`).
    #[must_use]
    pub fn snapped(self, resolutions: &[u32]) -> Self {
        let limit = (!self.is_full()).then_some(PRESCAN_MAX);
        let dpi = nearest(self.dpi(), resolutions, limit);
        if self.is_full() {
            Self::Full(dpi)
        } else {
            Self::Preview(dpi)
        }
    }

    /// The Prescan bar's button text, e.g. `"Scan  300 dpi"` or `"Prescan (+scan)  75 dpi"`
    /// (ScanIt's own `show_resolutions`).
    #[must_use]
    pub fn button_label(self) -> String {
        let name = if self.is_full() {
            "Scan"
        } else {
            "Prescan (+scan)"
        };
        format!("{name}  {} dpi", self.dpi())
    }
}

/// The resolution of `resolutions` closest to `dpi`, among those at most `limit` (or all of
/// them, if none qualify or there is no limit); ties favour the lower one.
fn nearest(dpi: u32, resolutions: &[u32], limit: Option<u32>) -> u32 {
    let capped: Vec<u32> = resolutions
        .iter()
        .copied()
        .filter(|r| limit.is_none_or(|l| *r <= l))
        .collect();
    let choices = if capped.is_empty() {
        resolutions
    } else {
        &capped
    };
    choices
        .iter()
        .copied()
        .min_by_key(|r| (r.abs_diff(dpi), *r))
        .unwrap_or(dpi)
}

/// One line of the Prescan bar's resolution menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpiMenuLine {
    /// A disabled header ("Preview + scan" or "Full scan").
    Header(bool),
    /// A pickable resolution; `current` is whether it is the one now in use.
    Choice(PrescanMode, bool),
}

/// The Prescan bar's resolution menu: "Preview + scan" (every resolution up to
/// [`PRESCAN_MAX`]), then "Full scan" (every resolution), the current one ticked
/// (ScanIt's own `fill_prescan_menu`).
#[must_use]
pub fn dpi_menu_lines(resolutions: &[u32], current: PrescanMode) -> Vec<DpiMenuLine> {
    let mut lines = Vec::new();
    for full in [false, true] {
        let dpis: Vec<u32> = resolutions
            .iter()
            .copied()
            .filter(|dpi| full || *dpi <= PRESCAN_MAX)
            .collect();
        if dpis.is_empty() {
            continue;
        }
        lines.push(DpiMenuLine::Header(full));
        for dpi in dpis {
            let mode = if full {
                PrescanMode::Full(dpi)
            } else {
                PrescanMode::Preview(dpi)
            };
            lines.push(DpiMenuLine::Choice(mode, mode == current));
        }
    }
    lines
}

/// The status bar's size text, e.g. `"2551 x 3507 px, 25.6 MB"` (ScanIt's own `size_label`).
#[must_use]
pub fn size_text(width: u32, height: u32, channels: usize) -> String {
    let mb = f64::from(width) * f64::from(height) * channels as f64 / (1024.0 * 1024.0);
    format!("{width} x {height} px, {mb:.1} MB")
}

/// A mm rectangle of the given fixed size, centred on a bed of `bed_w` x `bed_h`.
#[must_use]
pub fn centered(size_mm: (f64, f64), bed_w: f64, bed_h: f64) -> Rect {
    Rect::new(
        (bed_w - size_mm.0) / 2.0,
        (bed_h - size_mm.1) / 2.0,
        size_mm.0,
        size_mm.1,
    )
    .clamped(bed_w, bed_h)
}

/// Every whole mm along a bed edge of `bed_mm`, for the coordinate ruler band (the window shows
/// those its scale leaves room for); capped so a huge bed cannot make an unbounded list.
#[must_use]
pub fn ruler_ticks(bed_mm: f64) -> Vec<i32> {
    let count = bed_mm.floor().clamp(0.0, 2000.0) as i32;
    (0..=count).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESOLUTIONS: [u32; 8] = [75, 100, 150, 200, 300, 400, 600, 1200];

    #[test]
    fn preview_mode_is_capped_at_prescan_max() {
        assert_eq!(
            PrescanMode::Preview(1200).snapped(&RESOLUTIONS),
            PrescanMode::Preview(200)
        );
        assert_eq!(
            PrescanMode::Full(1200).snapped(&RESOLUTIONS),
            PrescanMode::Full(1200)
        );
    }

    #[test]
    fn button_label_matches_scanit() {
        assert_eq!(PrescanMode::Full(300).button_label(), "Scan  300 dpi");
        assert_eq!(
            PrescanMode::Preview(75).button_label(),
            "Prescan (+scan)  75 dpi"
        );
    }

    #[test]
    fn dpi_menu_has_a_header_before_each_group_and_ticks_the_current_choice() {
        let lines = dpi_menu_lines(&RESOLUTIONS, PrescanMode::Preview(75));
        assert_eq!(lines[0], DpiMenuLine::Header(false));
        assert!(lines.contains(&DpiMenuLine::Choice(PrescanMode::Preview(75), true)));
        assert!(lines.contains(&DpiMenuLine::Choice(PrescanMode::Full(75), false)));
        assert!(lines.contains(&DpiMenuLine::Header(true)));
        // every resolution appears in the full-scan group, but only <= PRESCAN_MAX in the
        // preview one
        let preview_choices = lines
            .iter()
            .filter(|l| matches!(l, DpiMenuLine::Choice(PrescanMode::Preview(_), _)))
            .count();
        let full_choices = lines
            .iter()
            .filter(|l| matches!(l, DpiMenuLine::Choice(PrescanMode::Full(_), _)))
            .count();
        assert_eq!(full_choices, RESOLUTIONS.len());
        assert!(preview_choices < full_choices);
    }

    #[test]
    fn size_text_matches_scanit() {
        assert_eq!(size_text(100, 100, 3), "100 x 100 px, 0.0 MB");
    }

    #[test]
    fn a_fixed_size_is_centred_on_the_bed() {
        let r = centered((210.0, 297.0), 216.0, 297.0);
        assert!((r.x - 3.0).abs() < 1e-9);
        assert_eq!(r.y, 0.0);
    }

    #[test]
    fn ruler_ticks_cover_the_bed_every_mm_and_stay_bounded() {
        let ticks = ruler_ticks(297.5);
        assert_eq!(ticks[0], 0);
        assert_eq!(*ticks.last().unwrap(), 297);
        assert!(ruler_ticks(1_000_000.0).len() <= 2001);
        assert!(ruler_ticks(f64::NAN).len() <= 1);
    }
}
