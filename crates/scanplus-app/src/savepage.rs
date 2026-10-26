//! The Save page and the Settings window as data, without Slint (ScanIt's own `save_pane.py`
//! and `settings_dialog.py`): what their boxes hold, which [`SaveChoice`] that makes, and the
//! file names a save will write. The window only shows a [`SaveForm`] / [`SettingsForm`] and
//! reads it back.

use std::path::{Path, PathBuf};

use scanplus_core::output::{FileType, TiffCompression, file_paths};

use crate::saving::SaveChoice;
use crate::session::CardKey;

/// Every TIFF compression, in the order the boxes list them.
pub const TIFF_ALL: [TiffCompression; 3] = [
    TiffCompression::None,
    TiffCompression::Lzw,
    TiffCompression::Zip,
];

/// The Save page's tabs, one per file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaveTab {
    /// PDF: one file or one each.
    Pdf,
    /// JPEG: one each, with a quality.
    Jpeg,
    /// TIFF: one file or one each, with a compression.
    Tiff,
    /// PNG: one each.
    Png,
}

impl SaveTab {
    /// The tabs in order (ScanIt's own `TABS`).
    pub const ALL: [Self; 4] = [Self::Pdf, Self::Jpeg, Self::Tiff, Self::Png];

    /// The format the tab saves.
    #[must_use]
    pub fn file_type(self) -> FileType {
        match self {
            Self::Pdf => FileType::Pdf,
            Self::Jpeg => FileType::Jpeg,
            Self::Tiff => FileType::Tiff,
            Self::Png => FileType::Png,
        }
    }

    /// The tab a choice is made on.
    #[must_use]
    pub fn of(choice: SaveChoice) -> Self {
        match choice.file_type() {
            FileType::Pdf => Self::Pdf,
            FileType::Jpeg => Self::Jpeg,
            FileType::Tiff => Self::Tiff,
            FileType::Png => Self::Png,
        }
    }

    /// Its place among the tabs.
    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

/// What the Save page's boxes hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveForm {
    /// The tab chosen.
    pub tab: SaveTab,
    /// PDF tab: all in one file.
    pub pdf_one: bool,
    /// TIFF tab: all in one file.
    pub tiff_one: bool,
    /// JPEG quality, 10 .. 100.
    pub quality: u8,
    /// TIFF compression.
    pub tiff: TiffCompression,
    /// The folder.
    pub folder: String,
}

impl SaveForm {
    /// The page filled in from the last choice (ScanIt's own `SavePane.start`).
    #[must_use]
    pub fn start(choice: SaveChoice, folder: &Path, quality: u8, tiff: TiffCompression) -> Self {
        Self {
            tab: SaveTab::of(choice),
            pdf_one: choice != SaveChoice::PdfEach,
            tiff_one: choice == SaveChoice::TiffOne,
            quality: quality.clamp(10, 100),
            tiff,
            folder: folder.to_string_lossy().into_owned(),
        }
    }

    /// The choice the boxes make (ScanIt's own `choice_for`).
    #[must_use]
    pub fn choice(&self) -> SaveChoice {
        match self.tab {
            SaveTab::Pdf if self.pdf_one => SaveChoice::PdfOne,
            SaveTab::Pdf => SaveChoice::PdfEach,
            SaveTab::Tiff if self.tiff_one => SaveChoice::TiffOne,
            SaveTab::Tiff => SaveChoice::TiffEach,
            SaveTab::Jpeg => SaveChoice::JpegEach,
            SaveTab::Png => SaveChoice::PngEach,
        }
    }

    /// The folder typed, without spaces around it.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        PathBuf::from(self.folder.trim())
    }

    /// The files Save writes now for scans named `names` (a name already taken gets -2, -3 ...).
    #[must_use]
    pub fn paths(&self, names: &[String]) -> Vec<PathBuf> {
        let choice = self.choice();
        file_paths(
            &self.folder(),
            names,
            choice.file_type().extension(),
            choice.one_file(),
        )
    }
}

/// Which cards the Save page saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveTarget {
    /// The ticked cards, or every listed one when none is ticked (the Save button).
    Listed,
    /// One card alone (its menu's Save...).
    One(CardKey),
}

/// The line that says which scans are saved (ScanIt's own `set_counts`).
#[must_use]
pub fn which_text(ticked: usize, total: usize) -> String {
    if ticked > 0 {
        format!("Saves the {ticked} ticked scan(s).")
    } else {
        format!("No scan is ticked: saves all {total} scan(s).")
    }
}

/// The label above the file names.
#[must_use]
pub fn files_label(count: usize) -> String {
    if count == 1 {
        "File:".to_owned()
    } else {
        format!("Files ({count}):")
    }
}

/// What File > Settings holds (ScanIt's own `AppOptions`).
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsForm {
    /// Start with the last Prescan / Scan choice, not Scan 300 dpi.
    pub remember_resolution: bool,
    /// The folder scans are saved to.
    pub folder: String,
    /// JPEG quality, 10 .. 100.
    pub quality: u8,
    /// TIFF compression.
    pub tiff: TiffCompression,
    /// The Percentage of new rulers, 50 .. 200.
    pub ruler_percent: f64,
}

impl SettingsForm {
    /// The Percentage typed, read like ScanIt's spin box: within 50 .. 200, two decimals.
    /// `None` when it is not a number.
    #[must_use]
    pub fn parse_percent(text: &str) -> Option<f64> {
        let value = text
            .trim()
            .trim_end_matches('%')
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())?;
        Some((value.clamp(50.0, 200.0) * 100.0).round() / 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boxes_make_the_choice_and_start_from_it() {
        for choice in SaveChoice::ALL {
            let form = SaveForm::start(choice, Path::new("x"), 90, TiffCompression::Lzw);
            assert_eq!(form.choice(), choice, "{choice:?}");
        }
        // the PDF tab remembers "one file" unless one each was chosen, the TIFF tab the other way
        let jpeg = SaveForm::start(
            SaveChoice::JpegEach,
            Path::new("x"),
            5,
            TiffCompression::Lzw,
        );
        assert!(jpeg.pdf_one && !jpeg.tiff_one);
        assert_eq!(jpeg.quality, 10);
        assert_eq!(SaveTab::Tiff.index(), 2);
    }

    #[test]
    fn one_file_lists_one_name_and_each_lists_them_all() {
        let folder = std::env::temp_dir().join(format!("scanplus-savepage-{}", std::process::id()));
        let names = vec!["a".to_owned(), "b".to_owned()];
        let mut form = SaveForm::start(SaveChoice::PdfOne, &folder, 90, TiffCompression::Lzw);
        assert_eq!(form.paths(&names), [folder.join("a.pdf")]);
        form.tab = SaveTab::Png;
        assert_eq!(
            form.paths(&names),
            [folder.join("a.png"), folder.join("b.png")]
        );
    }

    #[test]
    fn texts_and_percent_match_scanit() {
        assert_eq!(which_text(2, 5), "Saves the 2 ticked scan(s).");
        assert_eq!(which_text(0, 5), "No scan is ticked: saves all 5 scan(s).");
        assert_eq!(files_label(1), "File:");
        assert_eq!(files_label(3), "Files (3):");
        assert_eq!(SettingsForm::parse_percent("100,204 %"), Some(100.2));
        assert_eq!(SettingsForm::parse_percent("1000"), Some(200.0));
        assert_eq!(SettingsForm::parse_percent("x"), None);
    }
}
