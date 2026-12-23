//! Where the main window opens and how big (ScanIt's own `restoreGeometry`): where it was when
//! it was last closed, or else its preferred size, in both cases kept inside the screen's work
//! area (the screen less the taskbar), so a scaled screen never gets a window bigger than
//! itself. All in physical pixels, frame included. The Windows calls at the bottom (the work
//! area, finding, reading and moving the window) are this module's only `unsafe`.

/// A window's place: left, top, width, height in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub w: i32,
    /// Height.
    pub h: i32,
}

impl Place {
    /// The setting's text: `x,y,w,h`.
    #[must_use]
    pub fn stored(self) -> String {
        format!("{},{},{},{}", self.x, self.y, self.w, self.h)
    }

    /// Reads [`Place::stored`]; `None` for anything else (ScanIt's own geometry bytes, too).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(',').map(|p| p.trim().parse::<i32>().ok());
        let place = Self {
            x: parts.next()??,
            y: parts.next()??,
            w: parts.next()??,
            h: parts.next()??,
        };
        (parts.next().is_none() && place.w > 0 && place.h > 0).then_some(place)
    }
}

/// The window's place in `work`: `saved` when there is one, else `preferred` (width, height)
/// in the middle; shrunk to the work area and moved inside it.
#[must_use]
pub fn fit(saved: Option<Place>, preferred: (i32, i32), work: Place) -> Place {
    let (w, h) = saved.map_or(preferred, |s| (s.w, s.h));
    let w = w.clamp(1, work.w.max(1));
    let h = h.clamp(1, work.h.max(1));
    let (x, y) = saved.map_or(
        (work.x + (work.w - w) / 2, work.y + (work.h - h) / 2),
        |s| (s.x, s.y),
    );
    let x = x.clamp(work.x, work.x + work.w - w);
    let y = y.clamp(work.y, work.y + work.h - h);
    Place { x, y, w, h }
}

/// The main screen's work area, when Windows tells it.
#[must_use]
pub fn work_area() -> Option<Place> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
    let mut r = empty_rect();
    // SAFETY: SPI_GETWORKAREA writes one RECT to the pointer, which points at `r` and lives
    // past the call.
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0) };
    place_of(r).filter(|_| ok != 0)
}

/// The work area of the screen `place` is on (the nearest one when its screen is gone).
#[must_use]
pub fn work_area_at(place: Place) -> Option<Place> {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
    };
    let at = windows_sys::Win32::Foundation::RECT {
        left: place.x,
        top: place.y,
        right: place.x.checked_add(place.w)?,
        bottom: place.y.checked_add(place.h)?,
    };
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).ok()?,
        rcMonitor: empty_rect(),
        rcWork: empty_rect(),
        dwFlags: 0,
    };
    // SAFETY: `at` is only read during the call.
    let monitor = unsafe { MonitorFromRect(&raw const at, MONITOR_DEFAULTTONEAREST) };
    // SAFETY: `info` lives past the call and its size is set, as Windows asks.
    let ok = unsafe { GetMonitorInfoW(monitor, &raw mut info) };
    place_of(info.rcWork).filter(|_| ok != 0)
}

fn empty_rect() -> windows_sys::Win32::Foundation::RECT {
    windows_sys::Win32::Foundation::RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    }
}

fn place_of(r: windows_sys::Win32::Foundation::RECT) -> Option<Place> {
    let place = Place {
        x: r.left,
        y: r.top,
        w: r.right.checked_sub(r.left)?,
        h: r.bottom.checked_sub(r.top)?,
    };
    (place.w > 0 && place.h > 0).then_some(place)
}

/// This program's shown window titled `title`, found among the top-level windows.
fn window_titled(title: &str) -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };
    struct Search {
        title: Vec<u16>,
        found: HWND,
    }
    unsafe extern "system" fn each(h: HWND, data: LPARAM) -> i32 {
        // SAFETY: `data` is the `Search` `window_titled` passes, alive through `EnumWindows`.
        let search = unsafe { &mut *(data as *mut Search) };
        let mut process = 0u32;
        // SAFETY: `h` is a window Windows just named; the process id goes into a local.
        unsafe { GetWindowThreadProcessId(h, &raw mut process) };
        // SAFETY: as above, `h` is a live window handle.
        if process != std::process::id() || unsafe { IsWindowVisible(h) } == 0 {
            return 1;
        }
        let mut text = [0u16; 64];
        // SAFETY: the buffer holds 64 units and its length is passed with it.
        let n = unsafe { GetWindowTextW(h, text.as_mut_ptr(), 64) };
        let n = usize::try_from(n).unwrap_or(0).min(text.len());
        if text.get(..n) == Some(search.title.as_slice()) {
            search.found = h;
            return 0;
        }
        1
    }
    let mut search = Search {
        title: title.encode_utf16().collect(),
        found: std::ptr::null_mut(),
    };
    // SAFETY: the callback only reads `search` through the pointer, during this call.
    unsafe { EnumWindows(Some(each), (&raw mut search) as LPARAM) };
    (!search.found.is_null()).then_some(search.found)
}

/// The window titled `title`, as the number Windows' own windows take for their owner.
#[must_use]
pub fn window_handle(title: &str) -> Option<std::num::NonZeroIsize> {
    std::num::NonZeroIsize::new(window_titled(title)? as isize)
}

/// Where the window titled `title` is now, frame included; `None` while it is minimized or
/// maximized (its own size is then not what to keep).
#[must_use]
pub fn window_place(title: &str) -> Option<Place> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsZoomed};
    let h = window_titled(title)?;
    // SAFETY: `h` is a window of this program, found just now.
    if unsafe { IsIconic(h) } != 0 || unsafe { IsZoomed(h) } != 0 {
        return None;
    }
    let mut r = empty_rect();
    // SAFETY: as above; `r` lives past the call.
    let ok = unsafe { GetWindowRect(h, &raw mut r) };
    place_of(r).filter(|_| ok != 0)
}

/// Moves the window titled `title` to `place`, frame included.
pub fn put_window(title: &str, place: Place) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
    let Some(h) = window_titled(title) else {
        return;
    };
    // SAFETY: `h` is a window of this program, found just now.
    unsafe {
        SetWindowPos(
            h,
            std::ptr::null_mut(),
            place.x,
            place.y,
            place.w,
            place.h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Place = Place {
        x: 0,
        y: 0,
        w: 1920,
        h: 1040,
    };

    #[test]
    fn a_window_bigger_than_the_screen_is_shrunk_and_centred() {
        // 1300 x 820 at 150 %
        let p = fit(None, (1950, 1230), WORK);
        assert_eq!(
            p,
            Place {
                x: 0,
                y: 0,
                w: 1920,
                h: 1040
            }
        );
        let p = fit(None, (1300, 820), WORK);
        assert_eq!(
            p,
            Place {
                x: 310,
                y: 110,
                w: 1300,
                h: 820
            }
        );
    }

    #[test]
    fn a_saved_place_is_kept_on_the_screen() {
        let saved = Place::parse("1500, 900, 800, 600");
        assert_eq!(
            fit(saved, (1300, 820), WORK),
            Place {
                x: 1120,
                y: 440,
                w: 800,
                h: 600
            }
        );
        let saved = Place {
            x: 20,
            y: 30,
            w: 1000,
            h: 700,
        };
        assert_eq!(Place::parse(&saved.stored()), Some(saved));
        assert_eq!(fit(Some(saved), (1300, 820), WORK), saved);
    }

    #[test]
    fn a_place_belongs_to_the_screen_it_is_on() {
        let main = work_area().unwrap();
        let inside = Place {
            x: main.x + 10,
            y: main.y + 10,
            w: 100,
            h: 100,
        };
        assert_eq!(work_area_at(inside), Some(main));
        // far from every screen: the nearest one's
        let far = Place {
            x: 900_000,
            ..inside
        };
        assert!(work_area_at(far).is_some());
        assert_eq!(work_area_at(Place { x: i32::MAX, ..far }), None);
    }

    #[test]
    fn foreign_or_broken_text_is_no_place() {
        assert_eq!(Place::parse("@ByteArray(\u{1}\u{d9}\u{d0}\u{cb})"), None);
        assert_eq!(Place::parse("1,2,3"), None);
        assert_eq!(Place::parse("1,2,3,4,5"), None);
        assert_eq!(Place::parse("1,2,0,4"), None);
    }
}
