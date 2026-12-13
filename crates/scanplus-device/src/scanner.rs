//! What every scanner backend (demo, USB, WIA) provides. Methods may block for a long time;
//! callers run them off the UI thread.

use scanplus_core::model::{Capabilities, DeviceInfo, ScanRequest};
use scanplus_raster::Picture;

/// Why a scan could not be started or finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanError {
    /// The user pressed Abort before any part of the picture came in.
    Cancelled,
    /// The scanner could not be reached or refused the request; shown to the user as-is.
    Failed(String),
    /// It failed and the scanner stayed silent even after being reset: it needs another
    /// reset (Refresh) or switching off and on. Shown to the user as-is.
    Stuck(String),
}

impl std::fmt::Display for ScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => write!(f, "Stopped."),
            Self::Failed(message) | Self::Stuck(message) => write!(f, "{message}"),
        }
    }
}

/// What resetting one scanner gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    /// Whether the scanner answers again.
    pub answers: bool,
    /// What was done and what came back, for the log.
    pub note: String,
}

/// Reported while a scan is running.
#[derive(Debug, Clone)]
pub struct ScanProgress {
    /// How much of the scan is done, 0.0 .. 1.0.
    pub fraction: f64,
    /// A short phase name shown to the user (e.g. "Scanning").
    pub phase: &'static str,
    /// The lines scanned so far, so the part can be shown in place.
    pub partial: Picture,
    /// How many lines the finished scan will have.
    pub total_lines: u32,
}

/// Called with progress as a scan runs; does nothing by default.
pub fn no_progress(_progress: &ScanProgress) {}

/// Called to ask whether the user pressed Abort; never cancelled by default.
pub fn never_cancelled() -> bool {
    false
}

/// An opened scanner. `Send` so the interface can hand it to the scanning thread
/// (`AGENTS.md`: the scan runs off the UI thread).
pub trait Scanner: Send {
    /// What this device can do.
    fn capabilities(&self) -> &Capabilities;

    /// The scanned pictures, one per sheet (a flatbed gives one). Calls `progress` as lines
    /// come in and `cancelled` between strips; a scan stopped before its first strip is
    /// `Err(ScanError::Cancelled)`, one stopped partway keeps what came in (the rest of the
    /// picture padded white, see [`scanplus_raster::Picture::padded_to_height`]).
    fn scan(
        &self,
        request: ScanRequest,
        progress: &mut dyn FnMut(&ScanProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<Picture>, ScanError>;

    /// Releases the device. Does nothing by default.
    fn close(&mut self) {}
}

/// A way of reaching scanners (one driver model).
pub trait Backend {
    /// How this backend's devices are reached.
    fn kind(&self) -> scanplus_core::model::BackendKind;

    /// The devices this backend can currently see.
    fn devices(&self) -> Vec<DeviceInfo>;

    /// Brings back scanners left stuck by a cut-off scan (clears the pipes, empties them,
    /// aborts); one per device tried. Nothing to do by default.
    fn recover(&self) -> Vec<Recovery> {
        Vec::new()
    }

    /// Opens a device found by [`Backend::devices`].
    fn open(&self, info: &DeviceInfo) -> Result<Box<dyn Scanner>, ScanError>;
}
