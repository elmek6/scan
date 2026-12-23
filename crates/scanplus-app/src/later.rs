//! Work handed to the window's own thread: by a scan running beside it, or by the window itself
//! for a moment later (a timer).

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use iced::futures::Stream;
use iced::futures::channel::mpsc;

use crate::desk::SharedState;
use crate::window::MainWindow;

/// Something to do with the window and the session.
type Job = Box<dyn FnOnce(&mut MainWindow, &SharedState) + Send>;

static WAITING: Mutex<Vec<Job>> = Mutex::new(Vec::new());
static BELL: Mutex<Option<mpsc::UnboundedSender<()>>> = Mutex::new(None);

/// Does `job` on the window's thread as soon as it can.
pub fn post(job: impl FnOnce(&mut MainWindow, &SharedState) + Send + 'static) {
    WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Box::new(job));
    if let Some(bell) = &*BELL.lock().unwrap_or_else(PoisonError::into_inner) {
        let _ = bell.unbounded_send(());
    }
}

/// Does `job` on the window's thread after `wait`.
pub fn after(wait: Duration, job: impl FnOnce(&mut MainWindow, &SharedState) + Send + 'static) {
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        post(job);
    });
}

/// The work that waits, oldest first.
pub fn take() -> Vec<Job> {
    std::mem::take(&mut *WAITING.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Rings each time work was posted (and once at the start, for what was posted before).
pub fn bell() -> impl Stream<Item = ()> {
    let (sender, receiver) = mpsc::unbounded();
    let _ = sender.unbounded_send(());
    *BELL.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
    receiver
}

/// Ticks every `STEP`, for the marching ants, as long as somebody listens.
pub fn ticks() -> impl Stream<Item = ()> {
    const STEP: Duration = Duration::from_millis(120);
    let (mut sender, receiver) = mpsc::channel(1);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(STEP);
            if sender.try_send(()).is_err_and(|e| e.is_disconnected()) {
                return;
            }
        }
    });
    receiver
}
