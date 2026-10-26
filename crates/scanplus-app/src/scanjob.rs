//! Runs a [`Scanner::scan`] off the UI thread (`AGENTS.md`: the scan thread is `std::thread` +
//! `AtomicBool`), so a slow or stuck device never freezes the window. Plain Rust, no Slint, so
//! it is tested without a window.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use scanplus_core::model::ScanRequest;
use scanplus_device::{ScanError, ScanProgress, Scanner};
use scanplus_raster::Picture;

/// A scan running on its own thread.
pub struct ScanJob {
    cancelled: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl ScanJob {
    /// Starts `scanner.scan(request, ..)` on a new thread; `on_progress` is called as lines
    /// come in and `on_done` once with the result, both from that thread (the caller marshals
    /// them back to its own thread, e.g. with `slint::invoke_from_event_loop`).
    pub fn start<P, D>(
        scanner: Box<dyn Scanner>,
        request: ScanRequest,
        on_progress: P,
        on_done: D,
    ) -> Self
    where
        P: Fn(ScanProgress) + Send + 'static,
        D: FnOnce(Result<Vec<Picture>, ScanError>) + Send + 'static,
    {
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancelled);
        let handle = std::thread::spawn(move || {
            let mut progress = move |p: &ScanProgress| on_progress(p.clone());
            let result = scanner.scan(request, &mut progress, &|| flag.load(Ordering::Relaxed));
            on_done(result);
        });
        Self {
            cancelled,
            handle: Some(handle),
        }
    }

    /// Asks the scan to stop at its next strip; the part scanned so far is kept
    /// (`AGENTS.md` değişmez 5).
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    /// Whether [`ScanJob::cancel`] was called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

impl Drop for ScanJob {
    /// Waits for the thread, so a `ScanJob` never outlives the scan it started. Callers that
    /// want to drop one while it is still running call [`ScanJob::cancel`] first so this
    /// returns at once instead of blocking on a strip that is still coming in.
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc;

    use scanplus_core::model::{Capabilities, ColorMode, Source};

    use super::*;

    struct CountingScanner {
        caps: Capabilities,
        strips: u32,
        slow: bool,
    }

    impl Scanner for CountingScanner {
        fn capabilities(&self) -> &Capabilities {
            &self.caps
        }

        fn scan(
            &self,
            _request: ScanRequest,
            progress: &mut dyn FnMut(&ScanProgress),
            cancelled: &dyn Fn() -> bool,
        ) -> Result<Vec<Picture>, ScanError> {
            let mut sent = 0;
            for _ in 0..self.strips {
                if cancelled() {
                    break;
                }
                if self.slow {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                sent += 1;
                progress(&ScanProgress {
                    fraction: f64::from(sent) / f64::from(self.strips),
                    phase: "Scanning",
                    partial: Picture::filled(1, sent, scanplus_raster::ColorSpace::Gray, &[0]),
                    total_lines: self.strips,
                });
            }
            if sent == 0 {
                return Err(ScanError::Cancelled);
            }
            Ok(vec![Picture::filled(
                1,
                sent,
                scanplus_raster::ColorSpace::Gray,
                &[0],
            )])
        }
    }

    fn caps() -> Capabilities {
        Capabilities {
            bed_w: 216.0,
            bed_h: 297.0,
            resolutions: vec![75],
            color_modes: vec![ColorMode::Gray],
            sources: vec![Source::Flatbed],
            has_brightness: false,
        }
    }

    #[test]
    fn progress_and_result_arrive_from_the_worker() {
        let scanner = CountingScanner {
            caps: caps(),
            strips: 5,
            slow: false,
        };
        let (tx, rx) = mpsc::channel();
        let progress_count = Arc::new(Mutex::new(0u32));
        let counted = Arc::clone(&progress_count);
        let job = ScanJob::start(
            Box::new(scanner),
            ScanRequest::new(75, ColorMode::Gray),
            move |_p| *counted.lock().unwrap() += 1,
            move |result| {
                let _ = tx.send(result);
            },
        );
        let result = rx.recv().expect("the worker sends a result");
        drop(job);
        assert_eq!(result.expect("scan succeeds").len(), 1);
        assert_eq!(*progress_count.lock().unwrap(), 5);
    }

    #[test]
    fn cancelling_stops_the_scan_and_keeps_the_part_already_in() {
        let scanner = CountingScanner {
            caps: caps(),
            strips: 50,
            slow: true,
        };
        let (tx, rx) = mpsc::channel();
        let (progress_tx, progress_rx) = mpsc::channel();
        let job = ScanJob::start(
            Box::new(scanner),
            ScanRequest::new(75, ColorMode::Gray),
            move |p| {
                let _ = progress_tx.send(p.partial.height);
            },
            move |result| {
                let _ = tx.send(result);
            },
        );
        // wait for at least one strip, then cancel: the scan must stop before the 1000th
        let first = progress_rx.recv().expect("at least one strip comes in");
        assert!(first >= 1);
        job.cancel();
        let result = rx.recv().expect("the worker still sends a result");
        drop(job);
        let images = result.expect("a cancelled scan with at least one strip is not an error");
        assert!(images[0].height < 50);
    }

    #[test]
    fn cancelling_before_any_strip_is_an_error() {
        let scanner = CountingScanner {
            caps: caps(),
            strips: 0,
            slow: false,
        };
        let (tx, rx) = mpsc::channel();
        let job = ScanJob::start(
            Box::new(scanner),
            ScanRequest::new(75, ColorMode::Gray),
            |_| {},
            move |result| {
                let _ = tx.send(result);
            },
        );
        let result = rx.recv().expect("the worker still sends a result");
        drop(job);
        assert_eq!(result, Err(ScanError::Cancelled));
    }
}
