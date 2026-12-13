//! The scanners: the backend and scanner traits, the demo scanner, the Canon over direct USB
//! and Windows Image Acquisition as the fallback.

#[cfg(windows)]
mod canon;
mod demo;
mod scanner;
#[cfg(windows)]
mod usbscan;

#[cfg(windows)]
pub use canon::{CanonBackend, CanonScanner, recover_all};
pub use demo::{DemoBackend, DemoScanner};
pub use scanner::{
    Backend, Recovery, ScanError, ScanProgress, Scanner, never_cancelled, no_progress,
};
