//! Automatically numbered file names for saved scans (`scan0001.jpg`, `scan0002.jpg`, ... like
//! VueScan's default file name). Writing the files themselves (`scanplus-io`) needs a picture
//! and lives outside this crate.

use std::path::{Path, PathBuf};

/// The format a scan is saved as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileType {
    /// JPEG.
    Jpeg,
    /// TIFF.
    Tiff,
    /// PNG.
    Png,
    /// PDF.
    Pdf,
}

impl FileType {
    /// Every file type, in a fixed order.
    pub const ALL: [Self; 4] = [Self::Jpeg, Self::Tiff, Self::Png, Self::Pdf];

    /// The file name extension, including the dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => ".jpg",
            Self::Tiff => ".tif",
            Self::Png => ".png",
            Self::Pdf => ".pdf",
        }
    }

    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Tiff => "TIFF",
            Self::Png => "PNG",
            Self::Pdf => "PDF",
        }
    }

    /// Whether this format can hold more than one page in a single file.
    #[must_use]
    pub fn multi_page(self) -> bool {
        matches!(self, Self::Pdf | Self::Tiff)
    }
}

/// How a saved TIFF's pixels are compressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TiffCompression {
    /// No compression.
    None,
    /// LZW.
    Lzw,
    /// Deflate (ZIP).
    Zip,
}

impl TiffCompression {
    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Lzw => "LZW",
            Self::Zip => "ZIP",
        }
    }
}

/// How saved scans are written to disk.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OutputOptions {
    /// Destination folder.
    pub folder: PathBuf,
    /// File name without its number or extension.
    pub base_name: String,
    /// File format.
    pub file_type: FileType,
    /// JPEG quality, 0 .. 100.
    pub jpeg_quality: u8,
    /// TIFF compression.
    pub tiff_compression: TiffCompression,
    /// PDF/TIFF: all pages of a session in one file.
    pub multi_page: bool,
}

impl OutputOptions {
    /// Default options for a folder: JPEG at quality 90, numbered `scan0001.jpg` and so on.
    #[must_use]
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            base_name: "scan".to_owned(),
            file_type: FileType::Jpeg,
            jpeg_quality: 90,
            tiff_compression: TiffCompression::Lzw,
            multi_page: false,
        }
    }
}

/// The highest `<base><nnnn><ext>` number already used by a file name, case-insensitively,
/// ignoring names that do not fit the pattern exactly.
fn highest_number(name: &str, base_name: &str, extension: &str) -> Option<u64> {
    let lower = name.to_ascii_lowercase();
    let base_lower = base_name.to_ascii_lowercase();
    let ext_lower = extension.to_ascii_lowercase();
    if !lower.starts_with(&base_lower) || !lower.ends_with(&ext_lower) {
        return None;
    }
    let mid = &name[base_name.len()..name.len().checked_sub(extension.len())?];
    if mid.is_empty() || !mid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    mid.parse().ok()
}

/// The first unused `<base><nnnn><ext>` in `folder`, numbered after the highest existing one. A
/// folder that cannot be read counts as empty, so numbering starts at `0001`.
#[must_use]
pub fn next_path(folder: &Path, base_name: &str, extension: &str) -> PathBuf {
    let highest = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            highest_number(&entry.file_name().to_string_lossy(), base_name, extension)
        })
        .max()
        .unwrap_or(0);
    folder.join(format!("{base_name}{:04}{extension}", highest + 1))
}

/// `folder/name.ext`, or `name-2.ext` ... when that file already exists (or is in `taken`).
#[must_use]
pub fn free_path(folder: &Path, name: &str, extension: &str, taken: &[PathBuf]) -> PathBuf {
    let mut path = folder.join(format!("{name}{extension}"));
    let mut n = 2;
    while path.exists() || taken.contains(&path) {
        path = folder.join(format!("{name}-{n}{extension}"));
        n += 1;
    }
    path
}

/// The files a save writes: one named after the first scan, or one for each scan.
#[must_use]
pub fn file_paths(
    folder: &Path,
    names: &[String],
    extension: &str,
    one_file: bool,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let slice = if one_file {
        &names[..names.len().min(1)]
    } else {
        names
    };
    for name in slice {
        paths.push(free_path(folder, name, extension, &paths));
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_path_numbers() {
        let dir = std::env::temp_dir().join(format!("scanplus-core-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        assert_eq!(
            next_path(&dir, "scan", ".jpg").file_name().unwrap(),
            "scan0001.jpg"
        );
        std::fs::write(dir.join("scan0007.jpg"), []).expect("write");
        std::fs::write(dir.join("scan0009.png"), []).expect("write");
        assert_eq!(
            next_path(&dir, "scan", ".jpg").file_name().unwrap(),
            "scan0008.jpg"
        );

        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn missing_folder_counts_as_empty() {
        let dir = std::env::temp_dir().join("scanplus-core-test-missing-does-not-exist");
        assert_eq!(
            next_path(&dir, "scan", ".jpg").file_name().unwrap(),
            "scan0001.jpg"
        );
    }

    #[test]
    fn free_path_avoids_taken_names() {
        let dir =
            std::env::temp_dir().join(format!("scanplus-core-test-free-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("scan.jpg"), []).expect("write");

        assert_eq!(
            free_path(&dir, "scan", ".jpg", &[]).file_name().unwrap(),
            "scan-2.jpg"
        );
        let taken = vec![dir.join("scan-2.jpg")];
        assert_eq!(
            free_path(&dir, "scan", ".jpg", &taken).file_name().unwrap(),
            "scan-3.jpg"
        );

        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
