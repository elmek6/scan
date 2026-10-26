//! The local time a scan is named after (`session::stamp_name`; ScanIt's own `datetime.now()`).
//! `std` only knows UTC; the local time comes from Windows.

use scanplus_core::session::Timestamp;

/// The computer's local time now.
#[cfg(windows)]
#[must_use]
pub fn now() -> Timestamp {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: GetLocalTime only writes the SYSTEMTIME it is given a pointer to, which lives on
    // this stack frame for the whole call.
    unsafe { GetLocalTime(&raw mut t) };
    Timestamp {
        year: i32::from(t.wYear),
        month: u32::from(t.wMonth),
        day: u32::from(t.wDay),
        hour: u32::from(t.wHour),
        minute: u32::from(t.wMinute),
        second: u32::from(t.wSecond),
    }
}

/// Without Windows: UTC, which is enough to tell scans apart.
#[cfg(not(windows))]
#[must_use]
pub fn now() -> Timestamp {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let day = secs % 86_400;
    Timestamp {
        year: 1970,
        month: 1,
        day: 1,
        hour: (day / 3600) as u32,
        minute: (day / 60 % 60) as u32,
        second: (day % 60) as u32,
    }
}
