//! Writing the scans and whole beds of the session to files, without Slint (ScanIt's own
//! `MainWindow.outputs` / `save` and `session_panel.SaveChoice`): which pictures go out, finished
//! with their own corrections, under which names, in one file or one each.

use std::io;
use std::path::{Path, PathBuf};

use scanplus_core::output::{FileType, OutputOptions, TiffCompression, free_path};
use scanplus_core::process::Adjustments;
use scanplus_raster::Picture;

use crate::session::{Batch, CardKey, RawScan, ScanKey, Session};

/// How the chosen pictures are saved (ScanIt's own `SaveChoice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaveChoice {
    /// All of them in one PDF.
    PdfOne,
    /// One PDF each.
    PdfEach,
    /// All of them in one TIFF.
    TiffOne,
    /// One JPEG each.
    JpegEach,
    /// One PNG each.
    PngEach,
    /// One TIFF each.
    TiffEach,
}

impl SaveChoice {
    /// Every choice, in the order the Save page lists them.
    pub const ALL: [Self; 6] = [
        Self::PdfOne,
        Self::PdfEach,
        Self::TiffOne,
        Self::JpegEach,
        Self::PngEach,
        Self::TiffEach,
    ];

    /// The file format.
    #[must_use]
    pub fn file_type(self) -> FileType {
        match self {
            Self::PdfOne | Self::PdfEach => FileType::Pdf,
            Self::TiffOne | Self::TiffEach => FileType::Tiff,
            Self::JpegEach => FileType::Jpeg,
            Self::PngEach => FileType::Png,
        }
    }

    /// Whether every picture goes into one file.
    #[must_use]
    pub fn one_file(self) -> bool {
        matches!(self, Self::PdfOne | Self::TiffOne)
    }

    /// The name stored in the settings (ScanIt stored the enum member's name).
    #[must_use]
    pub fn stored_name(self) -> &'static str {
        match self {
            Self::PdfOne => "PDF_ONE",
            Self::PdfEach => "PDF_EACH",
            Self::TiffOne => "TIFF_ONE",
            Self::JpegEach => "JPEG_EACH",
            Self::PngEach => "PNG_EACH",
            Self::TiffEach => "TIFF_EACH",
        }
    }

    /// The choice a stored name refers to.
    #[must_use]
    pub fn parse(stored: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.stored_name() == stored)
    }
}

/// The name a TIFF compression is stored under (ScanIt stored the enum member's name).
#[must_use]
pub fn tiff_name(compression: TiffCompression) -> &'static str {
    match compression {
        TiffCompression::None => "NONE",
        TiffCompression::Lzw => "LZW",
        TiffCompression::Zip => "ZIP",
    }
}

/// The TIFF compression a stored name refers to.
#[must_use]
pub fn tiff_from_name(stored: &str) -> Option<TiffCompression> {
    [
        TiffCompression::None,
        TiffCompression::Lzw,
        TiffCompression::Zip,
    ]
    .into_iter()
    .find(|c| tiff_name(*c) == stored)
}

/// How files are written, besides the choice: where, and the format options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveOptions {
    /// The folder files go to (a Save As path overrides it).
    pub folder: PathBuf,
    /// JPEG quality, 1 .. 100.
    pub jpeg_quality: u8,
    /// TIFF compression.
    pub tiff_compression: TiffCompression,
}

/// One picture ready to be written: its file name (no extension), the scan it is (none for a
/// whole bed) and the finished picture at its resolution.
#[derive(Debug, Clone)]
pub struct Output {
    /// The file name without extension.
    pub name: String,
    /// The scan it is, to mark it saved.
    pub scan: Option<ScanKey>,
    /// The finished picture.
    pub picture: Picture,
    /// Its resolution.
    pub dpi: f64,
}

/// A scan finished with its own corrections and its rulers, as it is saved.
#[must_use]
pub fn finished(scan: &RawScan) -> Picture {
    let picture = scanplus_raster::apply(&scan.image, &scan.adjust());
    scanplus_raster::burn_rulers(&picture, &scan.rulers, scan.dpi)
}

/// A group's whole bed with the corrections of the preview, as it is shown.
#[must_use]
pub fn batch_picture(batch: &Batch, preview_adjust: &Adjustments) -> Picture {
    scanplus_raster::apply(&batch.image, preview_adjust)
}

/// The file names of the given cards, in order.
#[must_use]
pub fn output_names(session: &Session, keys: &[CardKey]) -> Vec<String> {
    keys.iter()
        .filter_map(|key| match key {
            CardKey::Batch(b) => session.batch(*b).map(Batch::file_name),
            CardKey::Scan(s) => session.scan(*s).map(|scan| scan.name.clone()),
        })
        .collect()
}

/// The given cards as pictures ready to save, in the given order.
#[must_use]
pub fn outputs(session: &Session, keys: &[CardKey], preview_adjust: &Adjustments) -> Vec<Output> {
    keys.iter()
        .filter_map(|key| match key {
            CardKey::Batch(b) => session.batch(*b).map(|batch| Output {
                name: batch.file_name(),
                scan: None,
                picture: batch_picture(batch, preview_adjust),
                dpi: f64::from(batch.info.dpi),
            }),
            CardKey::Scan(s) => session.scan(*s).map(|scan| Output {
                name: scan.name.clone(),
                scan: Some(scan.key),
                picture: finished(scan),
                dpi: scan.dpi,
            }),
        })
        .collect()
}

/// Writes `items`: into `path` (Save As: everything in that one file), into one file named
/// after the first, or one file each named after itself; a name already taken gets `-2`, `-3`
/// ... Returns the files written.
///
/// # Errors
/// When the folder cannot be made or a file cannot be written.
pub fn save(
    items: &[Output],
    choice: SaveChoice,
    options: &SaveOptions,
    path: Option<&Path>,
) -> io::Result<Vec<PathBuf>> {
    let Some(first) = items.first() else {
        return Ok(Vec::new());
    };
    let folder = path
        .and_then(Path::parent)
        .map_or_else(|| options.folder.clone(), Path::to_path_buf);
    std::fs::create_dir_all(&folder)?;
    let file_type = choice.file_type();
    let ext = file_type.extension();
    let opts = OutputOptions {
        folder: folder.clone(),
        base_name: first.name.clone(),
        file_type,
        jpeg_quality: options.jpeg_quality.clamp(1, 100),
        tiff_compression: options.tiff_compression,
        multi_page: choice.one_file() || path.is_some(),
    };
    let pages: Vec<(Picture, f64)> = items.iter().map(|o| (o.picture.clone(), o.dpi)).collect();
    if let Some(path) = path {
        return scanplus_io::save_pages(&pages, &opts, Some(path));
    }
    if choice.one_file() {
        let target = free_path(&folder, &first.name, ext, &[]);
        return scanplus_io::save_pages(&pages, &opts, Some(&target));
    }
    let mut written: Vec<PathBuf> = Vec::new();
    for item in items {
        let target = free_path(&folder, &item.name, ext, &written);
        written.extend(scanplus_io::save_pages(
            &[(item.picture.clone(), item.dpi)],
            &opts,
            Some(&target),
        )?);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use scanplus_core::session::{ScanSettings, Timestamp};
    use scanplus_raster::ColorSpace;

    use super::*;
    use crate::session::PreviewInfo;

    fn session() -> (Session, Vec<CardKey>) {
        let mut s = Session::new();
        let b = s.add_batch(
            Picture::filled(30, 40, ColorSpace::Rgb, &[250, 250, 250]),
            PreviewInfo {
                dpi: 75,
                mode: scanplus_core::model::ColorMode::Color,
                source: scanplus_core::model::Source::Flatbed,
            },
            true,
            Timestamp {
                year: 2026,
                month: 10,
                day: 26,
                hour: 9,
                minute: 5,
                second: 7,
            },
            &Adjustments::default(),
        );
        let a = s.add_scan(
            Picture::filled(10, 10, ColorSpace::Gray, &[100]),
            300.0,
            "scan-a",
            "Demo",
            ScanSettings::default(),
            Some(b),
            false,
        );
        (s, vec![CardKey::Batch(b), CardKey::Scan(a)])
    }

    fn temp_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir()
            .join("scanplus-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn choices_round_trip_their_stored_names() {
        for c in SaveChoice::ALL {
            assert_eq!(SaveChoice::parse(c.stored_name()), Some(c));
        }
        assert!(SaveChoice::PdfOne.one_file());
        assert!(!SaveChoice::JpegEach.one_file());
    }

    #[test]
    fn a_whole_bed_is_named_after_its_time_and_a_scan_after_itself() {
        let (s, keys) = session();
        assert_eq!(output_names(&s, &keys), ["2026_10_26-09_05.07", "scan-a"]);
        let out = outputs(&s, &keys, &Adjustments::default());
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].scan, None);
        assert_eq!(out[0].dpi, 75.0);
        assert!(out[1].scan.is_some());
    }

    #[test]
    fn one_file_holds_everything_and_each_writes_one_per_picture() {
        let (s, keys) = session();
        let folder = temp_folder("save");
        let options = SaveOptions {
            folder: folder.clone(),
            jpeg_quality: 90,
            tiff_compression: TiffCompression::Lzw,
        };
        let out = outputs(&s, &keys, &Adjustments::default());
        let one = save(&out, SaveChoice::PdfOne, &options, None).unwrap();
        assert_eq!(one, [folder.join("2026_10_26-09_05.07.pdf")]);
        // the same again: the name is taken, so it gets -2
        let again = save(&out, SaveChoice::PdfOne, &options, None).unwrap();
        assert_eq!(again, [folder.join("2026_10_26-09_05.07-2.pdf")]);
        let each = save(&out, SaveChoice::PngEach, &options, None).unwrap();
        assert_eq!(
            each,
            [
                folder.join("2026_10_26-09_05.07.png"),
                folder.join("scan-a.png")
            ]
        );
        assert!(each.iter().all(|p| p.exists()));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
