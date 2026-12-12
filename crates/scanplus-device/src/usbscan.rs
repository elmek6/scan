//! Talking to a USB scanner through Windows' own `usbscan` driver, without WIA: ReadFile and
//! WriteFile on the device go to the bulk pipes. Every transfer is overlapped and has a time
//! limit, so a scanner that does not answer never hangs the program (Python: `core/usbscan.py`).
//!
//! The only `unsafe` of the scanner code: calls into Win32, each with its reason.

use std::collections::HashSet;
use std::ffi::c_void;
use std::time::Duration;

use scanplus_canon::{Port, PortError};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
    SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
    SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile,
    WriteFile,
};
use windows_sys::Win32::System::IO::{
    CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentThread, GetThreadPriority, ResetEvent, SetThreadPriority,
    THREAD_PRIORITY_TIME_CRITICAL, WaitForSingleObject,
};
use windows_sys::core::GUID;

/// usbscan: vendor id, product id, bcdDevice, language.
const IOCTL_GET_DEVICE_DESCRIPTOR: u32 = 0x8000_2018;
/// usbscan: cancels the transfers waiting on a pipe (input: the pipe type).
const IOCTL_CANCEL_IO: u32 = 0x8000_2004;
/// usbscan: resets a pipe, clearing a stall (input: the pipe type).
const IOCTL_RESET_PIPE: u32 = 0x8000_201C;
/// usbscan pipe type: every pipe.
const ALL_PIPE: u32 = 3;
/// The still image device class.
const GUID_IMAGE: GUID = GUID::from_u128(0x6bdd1fc6_810f_11d0_bec7_08002be2092f);
/// The usbscan driver's class.
const GUID_USBSCAN: GUID = GUID::from_u128(0xa9260b60_9267_11d0_9fa1_00a0c9221e51);
/// How many old `\\.\UsbscanN` names are tried when no interface is found.
const OLD_NAMES: u32 = 32;
/// The most device interfaces looked at in one class (a sane computer has a few).
const MAX_INTERFACES: u32 = 256;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Opens a device path; `None` when it cannot be opened.
fn open_path(path: &str, flags: u32) -> Option<HANDLE> {
    let name = wide(path);
    // SAFETY: `name` is a NUL-terminated UTF-16 string that lives through the call; the other
    // arguments are plain values or null pointers CreateFileW accepts.
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            flags,
            std::ptr::null_mut(),
        )
    };
    (handle != INVALID_HANDLE_VALUE && !handle.is_null()).then_some(handle)
}

/// (vendor id, product id) of the device at a usbscan path; `None` if there is none.
pub fn device_ids(path: &str) -> Option<(u16, u16)> {
    let handle = open_path(path, 0)?;
    let mut descriptor = [0u16; 4];
    let mut got = 0u32;
    // SAFETY: `handle` is open; the output buffer is 8 bytes and its size is passed; `got` is
    // a valid out pointer; no input buffer and no OVERLAPPED (the handle is not overlapped).
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_GET_DEVICE_DESCRIPTOR,
            std::ptr::null(),
            0,
            descriptor.as_mut_ptr().cast::<c_void>(),
            std::mem::size_of_val(&descriptor) as u32,
            &mut got,
            std::ptr::null_mut(),
        )
    };
    // SAFETY: `handle` was opened above and is closed once.
    unsafe { CloseHandle(handle) };
    (ok != 0).then_some((descriptor[0], descriptor[1]))
}

/// Cancels what waits on every pipe of the device at `path` and resets the pipes, clearing a
/// stall left by a scan that was cut off. Which steps the driver refused is returned.
pub fn reset_pipes(path: &str) -> Result<(), String> {
    let handle = open_path(path, 0).ok_or_else(|| format!("Cannot open {path}"))?;
    let mut refused = Vec::new();
    for (name, code) in [("cancel", IOCTL_CANCEL_IO), ("reset", IOCTL_RESET_PIPE)] {
        let pipe = ALL_PIPE;
        let mut got = 0u32;
        // SAFETY: `handle` is open and not overlapped; the input is a 4-byte pipe type whose
        // size is passed; no output buffer; `got` is a valid out pointer.
        let ok = unsafe {
            DeviceIoControl(
                handle,
                code,
                (&pipe as *const u32).cast::<c_void>(),
                4,
                std::ptr::null_mut(),
                0,
                &mut got,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            // SAFETY: GetLastError only reads the calling thread's error code.
            let error = unsafe { GetLastError() };
            refused.push(format!("{name} (error {error})"));
        }
    }
    // SAFETY: `handle` was opened above and is closed once.
    unsafe { CloseHandle(handle) };
    if refused.is_empty() {
        Ok(())
    } else {
        Err(refused.join(", "))
    }
}

/// The paths of every present device interface of a class; empty when there is none.
fn interface_paths(guid: &GUID) -> Vec<String> {
    // SAFETY: `guid` is valid for the call; the other arguments are null/flags.
    let info = unsafe {
        SetupDiGetClassDevsW(
            guid,
            std::ptr::null(),
            std::ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if info == INVALID_HANDLE_VALUE as isize || info == 0 {
        return Vec::new();
    }
    let mut paths = Vec::new();
    for index in 0..MAX_INTERFACES {
        // SAFETY: SP_DEVICE_INTERFACE_DATA is plain integers and a GUID: all zeros is valid.
        let mut data: SP_DEVICE_INTERFACE_DATA = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
        // SAFETY: `info` is a live device info set, `guid` and `data` are valid, `data.cbSize`
        // is set as the call requires.
        let found =
            unsafe { SetupDiEnumDeviceInterfaces(info, std::ptr::null(), guid, index, &mut data) };
        if found == 0 {
            break;
        }
        if let Some(path) = interface_path(info, &data) {
            paths.push(path);
        }
    }
    // SAFETY: `info` came from SetupDiGetClassDevsW and is destroyed once.
    unsafe { SetupDiDestroyDeviceInfoList(info) };
    paths
}

/// The path of one device interface (SetupAPI wants its size asked first).
fn interface_path(info: isize, data: &SP_DEVICE_INTERFACE_DATA) -> Option<String> {
    let mut need = 0u32;
    // SAFETY: asking only for the size: null buffer of size 0 and a valid `need` out pointer.
    unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            info,
            data,
            std::ptr::null_mut(),
            0,
            &mut need,
            std::ptr::null_mut(),
        );
    }
    let header = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    let need_bytes = usize::try_from(need).ok().filter(|n| *n >= header)?;
    // u64 words keep the buffer aligned for the structure.
    let mut buffer = vec![0u64; need_bytes.div_ceil(8)];
    let detail = buffer
        .as_mut_ptr()
        .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    // SAFETY: `buffer` is at least `need` bytes and aligned, so `detail` points to room for
    // the header; cbSize is the header size as the API requires.
    unsafe { (*detail).cbSize = header as u32 };
    // SAFETY: `detail` points to a buffer of `need` bytes, whose size is passed.
    let ok = unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            info,
            data,
            detail,
            need,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return None;
    }
    let offset = std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
    let bytes = buffer.len() * 8;
    let units = bytes.checked_sub(offset)? / 2;
    // SAFETY: the path starts at `offset` inside `buffer` and `units` UTF-16 units fit in it;
    // `offset` is even, so the u16 pointer is aligned. The API wrote a NUL inside the buffer,
    // and the slice is cut at the first NUL (or taken whole when there is none).
    let all = unsafe {
        std::slice::from_raw_parts(
            buffer.as_ptr().cast::<u8>().add(offset).cast::<u16>(),
            units,
        )
    };
    let end = all.iter().position(|unit| *unit == 0).unwrap_or(all.len());
    Some(String::from_utf16_lossy(all.get(..end)?))
}

/// The device part of an interface path, without the interface class: the same for the same
/// device.
fn device_instance(path: &str) -> String {
    let lower = path.to_lowercase();
    match lower.rsplit_once('#') {
        Some((head, tail)) if tail.starts_with('{') => head.to_owned(),
        _ => lower,
    }
}

/// Every path that may be a USB scanner: one per device, else the old Usbscan names. A device
/// registered under both classes has two paths that differ in the trailing `#{guid}`; the first
/// one wins.
pub fn scanner_paths() -> Vec<String> {
    let mut seen = HashSet::new();
    let mut paths = Vec::new();
    for guid in [GUID_USBSCAN, GUID_IMAGE] {
        for path in interface_paths(&guid) {
            if seen.insert(device_instance(&path)) {
                paths.push(path);
            }
        }
    }
    if paths.is_empty() {
        (0..OLD_NAMES)
            .map(|i| format!("\\\\.\\Usbscan{i}"))
            .collect()
    } else {
        paths
    }
}

/// The calling thread at the highest priority while this lives: the scanner's buffer is small
/// and overflows (error 31) if its reader stops even a tenth of a second.
pub struct HighPriority {
    before: i32,
}

impl HighPriority {
    /// Raises the calling thread's priority until the value is dropped.
    pub fn now() -> Self {
        // SAFETY: GetCurrentThread returns a pseudo handle valid on this thread; reading and
        // setting its priority has no other effect.
        let before = unsafe {
            let before = GetThreadPriority(GetCurrentThread());
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            before
        };
        Self { before }
    }
}

impl Drop for HighPriority {
    fn drop(&mut self) {
        // SAFETY: as in `now`. It is made and dropped inside one call, so on the same thread.
        unsafe { SetThreadPriority(GetCurrentThread(), self.before) };
    }
}

/// An open usbscan device.
pub struct UsbScanPort {
    handle: HANDLE,
    event: HANDLE,
}

impl UsbScanPort {
    /// Opens the device at `path`.
    pub fn open(path: &str) -> Result<Self, PortError> {
        let handle = open_path(path, FILE_FLAG_OVERLAPPED).ok_or_else(|| {
            // SAFETY: GetLastError only reads the calling thread's error code.
            let code = unsafe { GetLastError() };
            PortError::Failed(format!("Cannot open {path} (error {code})"))
        })?;
        // SAFETY: all-null arguments make an unnamed, manual-reset, unsignalled event.
        let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if event.is_null() {
            // SAFETY: `handle` was opened above and is closed once.
            unsafe { CloseHandle(handle) };
            return Err(PortError::Failed("Cannot make an event.".to_owned()));
        }
        Ok(Self { handle, event })
    }

    /// One overlapped transfer of up to `buffer.len()` bytes; how many bytes moved.
    fn transfer(
        &mut self,
        write: bool,
        buffer: &mut [u8],
        timeout: Duration,
    ) -> Result<usize, PortError> {
        let length = u32::try_from(buffer.len())
            .map_err(|_| PortError::Failed("The transfer is too large.".to_owned()))?;
        // SAFETY: OVERLAPPED is plain integers and pointers: all zeros is valid.
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = self.event;
        // SAFETY: `self.event` is a live event.
        unsafe { ResetEvent(self.event) };
        // SAFETY: `handle` is open for overlapped I/O; `buffer` and `overlapped` stay alive and
        // in place until the transfer is finished or cancelled and waited for (below), and
        // `length` is the buffer length.
        let started = unsafe {
            if write {
                WriteFile(
                    self.handle,
                    buffer.as_ptr(),
                    length,
                    std::ptr::null_mut(),
                    &mut overlapped,
                )
            } else {
                ReadFile(
                    self.handle,
                    buffer.as_mut_ptr(),
                    length,
                    std::ptr::null_mut(),
                    &mut overlapped,
                )
            }
        };
        if started == 0 {
            // SAFETY: GetLastError only reads the calling thread's error code.
            let code = unsafe { GetLastError() };
            if code != ERROR_IO_PENDING {
                let what = if write { "Write" } else { "Read" };
                return Err(PortError::Failed(format!("{what} failed (error {code})")));
            }
        }
        let millis = u32::try_from(timeout.as_millis())
            .unwrap_or(u32::MAX)
            .saturating_sub(1)
            .max(1);
        let mut done = 0u32;
        // SAFETY: `self.event` is live.
        let waited = unsafe { WaitForSingleObject(self.event, millis) };
        if waited != WAIT_OBJECT_0 {
            // SAFETY: cancels our one pending transfer and waits until the driver is done with
            // `buffer` and `overlapped` (bWait = 1), so they may be dropped afterwards.
            unsafe {
                CancelIoEx(self.handle, &overlapped);
                GetOverlappedResult(self.handle, &overlapped, &mut done, 1);
            }
            return Err(PortError::Timeout);
        }
        // SAFETY: the transfer is finished (the event is set); `done` is a valid out pointer.
        let ok = unsafe { GetOverlappedResult(self.handle, &overlapped, &mut done, 0) };
        if ok == 0 {
            // SAFETY: GetLastError only reads the calling thread's error code.
            let code = unsafe { GetLastError() };
            return Err(PortError::Failed(format!("Transfer failed (error {code})")));
        }
        Ok(usize::try_from(done).unwrap_or(0))
    }
}

impl Port for UsbScanPort {
    fn write(&mut self, data: &[u8], timeout: Duration) -> Result<(), PortError> {
        let mut buffer = data.to_vec();
        let sent = self.transfer(true, &mut buffer, timeout)?;
        if sent == data.len() {
            Ok(())
        } else {
            Err(PortError::Failed(format!(
                "Only {sent} of {} bytes were sent.",
                data.len()
            )))
        }
    }

    fn read(&mut self, size: usize, timeout: Duration) -> Result<Vec<u8>, PortError> {
        let mut buffer = vec![0u8; size];
        let got = self.transfer(false, &mut buffer, timeout)?;
        buffer.truncate(got);
        Ok(buffer)
    }
}

impl Drop for UsbScanPort {
    fn drop(&mut self) {
        // SAFETY: both handles were opened by `open` and are closed once, here.
        unsafe {
            CloseHandle(self.event);
            CloseHandle(self.handle);
        }
    }
}
