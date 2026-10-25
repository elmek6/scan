//! The scanners: the backend and scanner traits, the demo scanner, the Canon over direct USB
//! and Windows Image Acquisition as the fallback.

mod demo;
mod scanner;

pub use demo::{DemoBackend, DemoScanner};
pub use scanner::{Backend, ScanError, ScanProgress, Scanner, never_cancelled, no_progress};
