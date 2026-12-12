//! The Canon session: the commands of one scan, over any [`Port`]. A fake port tests all of it
//! without a device; the real one (Windows usbscan) lives in `scanplus-device`.

use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::error::CanonError;
use crate::protocol::{
    Cmd, activate_data, block_read_chunk, block_request, check_answer, is_last_block, make_command,
    parse_block_header, select_source_data,
};

/// The first command after sleep may be swallowed: it gets a short time limit.
pub const FIRST_TIMEOUT: Duration = Duration::from_secs(2);
/// The head may be returning home (about 5 s) before the scanner answers.
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
/// How long a command is repeated while the scanner says it is busy.
pub const BUSY_WAIT: Duration = Duration::from_secs(20);
/// Time limit of the answers while a stuck scanner is brought back: short, it may be dead.
pub const RECOVER_TIMEOUT: Duration = Duration::from_secs(2);
/// Most bytes thrown away while a stuck scanner is emptied (a whole A4 at 600 dpi colour).
const DRAIN_LIMIT: usize = 120 * 1024 * 1024;
/// Time limit of one read while emptying.
const DRAIN_TIMEOUT: Duration = Duration::from_millis(500);
/// Size of one read while emptying.
const DRAIN_CHUNK: usize = 64 * 1024;
/// The most room made in advance for a scan's data (an A4 at 600 dpi colour is ~110 MB).
const MAX_EXPECTED: usize = 160 * 1024 * 1024;
/// Time limit of one write.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
/// Largest answer asked for in one read.
const ANSWER_SIZE: usize = 512;
/// Length of the STATUS answer data (with its checksum byte).
const STATUS_LEN: usize = 12;

/// Why a port transfer failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortError {
    /// The device did not answer in time.
    Timeout,
    /// The transfer failed; the reason is shown to the user.
    Failed(String),
}

/// A byte pipe to the scanner: a write and a read, each with a time limit.
pub trait Port {
    /// Sends all of `data`, or fails.
    fn write(&mut self, data: &[u8], timeout: Duration) -> Result<(), PortError>;
    /// Reads up to `size` bytes; fewer (even none) may come.
    fn read(&mut self, size: usize, timeout: Duration) -> Result<Vec<u8>, PortError>;
}

/// Why a session step failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    /// The scanner gave a bad answer.
    Protocol(CanonError),
    /// The scanner did not answer in time.
    Timeout,
    /// The port failed.
    Port(String),
    /// The scanner stayed busy for too long.
    StaysBusy,
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Protocol(error) => write!(f, "{error}"),
            Self::Timeout => write!(
                f,
                "The scanner does not answer. Switch it off and on again."
            ),
            Self::Port(reason) => write!(f, "{reason}"),
            Self::StaysBusy => write!(f, "The scanner stays busy."),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<CanonError> for SessionError {
    fn from(error: CanonError) -> Self {
        Self::Protocol(error)
    }
}

impl From<PortError> for SessionError {
    fn from(error: PortError) -> Self {
        match error {
            PortError::Timeout => Self::Timeout,
            PortError::Failed(reason) => Self::Port(reason),
        }
    }
}

/// The protocol over an open port.
pub struct Session<P: Port> {
    port: P,
    /// How long to wait before asking again while the scanner is busy.
    pub busy_pause: Duration,
    /// The last image blocks of the scan (size, bytes read, time, error), to find where a scan
    /// that stalls dies. Never the image itself.
    pub trace: Vec<String>,
    /// How many image bytes the scan should bring: room for them is made before the first
    /// block, so the reading never stops to move what came in so far.
    pub expected_len: usize,
    last_write_ms: u128,
    started: Instant,
}

impl<P: Port> Session<P> {
    /// A session over `port`.
    pub fn new(port: P) -> Self {
        Self {
            port,
            busy_pause: Duration::from_millis(500),
            trace: Vec::new(),
            expected_len: 0,
            last_write_ms: 0,
            started: Instant::now(),
        }
    }

    /// The port, given back (to close it).
    pub fn into_port(self) -> P {
        self.port
    }

    /// One command and its answer; the data of the answer (without checksum byte).
    pub fn exec(
        &mut self,
        cmd: Cmd,
        data: &[u8],
        answer_len: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, SessionError> {
        self.port
            .write(&make_command(cmd, data, answer_len)?, WRITE_TIMEOUT)?;
        let answer = self.port.read(ANSWER_SIZE, timeout)?;
        Ok(check_answer(&answer, answer_len)?.to_vec())
    }

    /// [`Session::exec`] repeated while the scanner is busy (its head returning home).
    pub fn exec_when_ready(&mut self, cmd: Cmd, data: &[u8]) -> Result<Vec<u8>, SessionError> {
        let end = Instant::now() + BUSY_WAIT;
        loop {
            match self.exec(cmd, data, 0, ANSWER_TIMEOUT) {
                Err(SessionError::Protocol(CanonError::Busy)) => {
                    if Instant::now() > end {
                        return Err(SessionError::StaysBusy);
                    }
                    sleep(self.busy_pause);
                }
                other => return other,
            }
        }
    }

    /// The scanner status data.
    pub fn status(&mut self, timeout: Duration) -> Result<Vec<u8>, SessionError> {
        self.exec(Cmd::Status, &[], STATUS_LEN, timeout)
    }

    /// The first status query; asked twice if the sleeping scanner swallows it.
    pub fn wake(&mut self) -> Result<Vec<u8>, SessionError> {
        match self.status(FIRST_TIMEOUT) {
            Err(SessionError::Timeout) => self.status(ANSWER_TIMEOUT),
            other => other,
        }
    }

    /// Switches a part of the scanner on or off.
    pub fn activate(&mut self, x: u8) -> Result<(), SessionError> {
        self.exec_when_ready(Cmd::Activate, &activate_data(x))
            .map(drop)
    }

    /// Starts the scan session.
    pub fn start_session(&mut self) -> Result<(), SessionError> {
        self.exec_when_ready(Cmd::StartSession, &[]).map(drop)
    }

    /// Chooses the feeder or the flatbed.
    pub fn select_source(&mut self, feeder: bool) -> Result<(), SessionError> {
        self.exec_when_ready(Cmd::SelectSource, &select_source_data(feeder))
            .map(drop)
    }

    /// Sends the scan parameters.
    pub fn send_scan_param(&mut self, data: &[u8]) -> Result<(), SessionError> {
        self.exec_when_ready(Cmd::ScanParam, data).map(drop)
    }

    /// (info, size) of the next image block; [`is_last_block`] tells the last one.
    pub fn request_block(&mut self, flag: u8) -> Result<(u8, usize), SessionError> {
        let start = Instant::now();
        self.port.write(&block_request(flag), WRITE_TIMEOUT)?;
        self.last_write_ms = start.elapsed().as_millis();
        let answer = self.port.read(ANSWER_SIZE, ANSWER_TIMEOUT)?;
        Ok(parse_block_header(&answer)?)
    }

    /// The `size` bytes of an image block; fewer if the scanner stops sending.
    pub fn read_block(&mut self, size: usize) -> Result<Vec<u8>, SessionError> {
        let mut out = Vec::with_capacity(size);
        while out.len() < size {
            let chunk = block_read_chunk(size - out.len());
            let data = self.port.read(chunk, ANSWER_TIMEOUT)?;
            if data.is_empty() {
                break;
            }
            out.extend_from_slice(&data);
        }
        Ok(out)
    }

    /// Stops the session; a failure does not matter.
    pub fn abort(&mut self) {
        let _ = self.exec(Cmd::AbortSession, &[], 0, ANSWER_TIMEOUT);
    }

    /// Adds a line to [`Session::trace`], with the time since the first block; only the last
    /// ones are kept.
    fn note(&mut self, line: String) {
        const KEEP: usize = 40;
        if self.trace.len() >= KEEP {
            self.trace.remove(0);
        }
        let ms = self.started.elapsed().as_millis();
        self.trace.push(format!("{ms:>7} ms  {line}"));
    }

    /// Throws away whatever the scanner still sends (data of a scan that was cut off); how many
    /// bytes came.
    pub fn drain(&mut self) -> usize {
        let mut thrown = 0usize;
        while thrown < DRAIN_LIMIT {
            match self.port.read(DRAIN_CHUNK, DRAIN_TIMEOUT) {
                Ok(data) if !data.is_empty() => thrown += data.len(),
                _ => break,
            }
        }
        thrown
    }

    /// Brings back a scanner left in the middle of a scan: empties it, aborts the session,
    /// asks its status. Short time limits; the status answer (or why there is none).
    pub fn recover(&mut self) -> Result<Vec<u8>, SessionError> {
        self.drain();
        let _ = self.exec(Cmd::AbortSession, &[], 0, RECOVER_TIMEOUT);
        self.drain();
        match self.status(RECOVER_TIMEOUT) {
            Err(SessionError::Timeout) => self.status(RECOVER_TIMEOUT),
            other => other,
        }
    }

    /// Leaves the scanner idle the way Canon's own software does; failures do not matter.
    pub fn finish(&mut self) {
        self.abort();
        let _ = self.status(ANSWER_TIMEOUT);
        let _ = self.status(ANSWER_TIMEOUT);
        let _ = self.activate(0);
        let _ = self.status(ANSWER_TIMEOUT);
    }

    /// Runs a whole scan: wake, session, parameters, then image blocks until the last one.
    /// `on_data` gets everything received so far after each block; `cancelled` is asked
    /// between blocks and ends the scan keeping what came in. `feeder` picks the feeder.
    pub fn acquire(
        &mut self,
        feeder: bool,
        scan_param: &[u8],
        on_data: &mut dyn FnMut(&[u8]),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, SessionError> {
        self.wake()?;
        self.activate(0)?;
        self.activate(4)?;
        self.start_session()?;
        // From here on the scanner is left idle whatever happens.
        let result = self.acquire_started(feeder, scan_param, on_data, cancelled);
        if result.is_ok() {
            self.finish();
        } else {
            // A scanner that stopped answering in the middle (or sent garbage) may still hold
            // image data: empty it and abort with short limits instead of 20 s per command.
            let _ = self.recover();
        }
        result
    }

    fn acquire_started(
        &mut self,
        feeder: bool,
        scan_param: &[u8],
        on_data: &mut dyn FnMut(&[u8]),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>, SessionError> {
        self.select_source(feeder)?;
        self.send_scan_param(scan_param)?;
        self.request_block(0)?;
        self.started = Instant::now();
        // capped: a bad size must not make a huge allocation
        let mut data = Vec::with_capacity(self.expected_len.min(MAX_EXPECTED));
        loop {
            if cancelled() {
                break;
            }
            let asked = Instant::now();
            let (info, size) = match self.request_block(4) {
                Ok(header) => header,
                Err(error) => {
                    self.note(format!("block request failed: {error:?}"));
                    return Err(error);
                }
            };
            let answered = asked.elapsed().as_millis();
            if size > 0 {
                let read_at = Instant::now();
                let block = match self.read_block(size) {
                    Ok(block) => block,
                    Err(error) => {
                        let total = data.len();
                        let ms = read_at.elapsed().as_millis();
                        self.note(format!(
                            "header {answered} ms; block of {size} failed after {ms} ms, total {total}: {error:?}"
                        ));
                        return Err(error);
                    }
                };
                let total = data.len() + block.len();
                let ms = read_at.elapsed().as_millis();
                self.note(format!(
                    "write {} header {answered} ms read {ms} ms info {info:#04x} size {size} got {} total {total}",
                    self.last_write_ms,
                    block.len()
                ));
                data.extend_from_slice(&block);
                on_data(&data);
            } else {
                self.note(format!("info {info:#04x} empty"));
            }
            if is_last_block(info) {
                break;
            }
            if size == 0 {
                sleep(Duration::from_millis(100));
            }
        }
        Ok(data)
    }
}
