//! Packets of the Canon protocol: command headers, checksums, answers and the small data blocks.
//!
//! A command is a 10 byte header (command code at 0, data length at 7, big endian) and optional
//! data ending in a checksum byte (the data bytes sum to 0 mod 256). An answer is a 2 byte status
//! and optional data, checksummed the same way.

use crate::error::CanonError;

/// Length of a command header in bytes.
pub const HEADER: usize = 10;
/// Info bits (`info & 0x38`) that mark the last image block.
pub const LAST_BLOCK: u8 = 0x28;
/// Length of the block request packet (READ_IMAGE).
pub const BLOCK_REQUEST_LEN: usize = 11;
/// Length of the ACTIVATE and SELECT_SOURCE data (before its checksum byte).
pub const SMALL_DATA_LEN: usize = 9;
/// Largest read asked for in one go.
const MAX_CHUNK: usize = 0x1000;
/// Reads of this size or more are cut down to a multiple of it.
const MIN_CHUNK: usize = 0x200;

/// Command codes, as sent on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Cmd {
    /// Start a scan session.
    StartSession = 0xDB20,
    /// Choose the flatbed or the feeder.
    SelectSource = 0xDD20,
    /// Send the scan parameters.
    ScanParam = 0xDE20,
    /// Ask for the scanner status.
    Status = 0xF320,
    /// Stop the session.
    AbortSession = 0xEF20,
    /// Ask for the next image block.
    ReadImage = 0xD420,
    /// Ask for error information.
    ErrorInfo = 0xFF20,
    /// Switch a part of the scanner on or off.
    Activate = 0xCF60,
}

impl Cmd {
    /// Every command code we know.
    pub const ALL: [Cmd; 8] = [
        Cmd::StartSession,
        Cmd::SelectSource,
        Cmd::ScanParam,
        Cmd::Status,
        Cmd::AbortSession,
        Cmd::ReadImage,
        Cmd::ErrorInfo,
        Cmd::Activate,
    ];

    /// The command code as sent on the wire.
    pub const fn code(self) -> u16 {
        self as u16
    }

    /// The command with this wire code, if we know it.
    pub fn from_code(code: u16) -> Option<Cmd> {
        Self::ALL.into_iter().find(|cmd| cmd.code() == code)
    }
}

/// The 2 byte status at the start of an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Status {
    /// The command was done.
    Ok = 0x0606,
    /// The scanner is busy; ask again later.
    Busy = 0x1414,
    /// The scanner failed.
    Failed = 0x1515,
}

impl Status {
    /// The status as sent on the wire.
    pub const fn code(self) -> u16 {
        self as u16
    }

    /// The status with this wire code, if we know it.
    pub fn from_code(code: u16) -> Option<Status> {
        [Status::Ok, Status::Busy, Status::Failed]
            .into_iter()
            .find(|status| status.code() == code)
    }
}

/// The byte that makes `data` sum to 0 mod 256.
pub fn checksum(data: &[u8]) -> u8 {
    data.iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte))
        .wrapping_neg()
}

/// A command packet. `data` (if any) gets a checksum byte; `answer_len` is added to the length
/// field, which tells the scanner how much it may answer.
pub fn make_command(cmd: Cmd, data: &[u8], answer_len: usize) -> Result<Vec<u8>, CanonError> {
    let body_len = if data.is_empty() { 0 } else { data.len() + 1 };
    let length = body_len
        .checked_add(answer_len)
        .and_then(|len| u16::try_from(len).ok())
        .ok_or(CanonError::TooLarge)?;
    let mut out = Vec::with_capacity(HEADER + body_len);
    out.extend_from_slice(&cmd.code().to_be_bytes());
    out.extend_from_slice(&[0; 5]);
    out.extend_from_slice(&length.to_be_bytes());
    out.push(0);
    if !data.is_empty() {
        out.extend_from_slice(data);
        out.push(checksum(data));
    }
    Ok(out)
}

/// The data of an answer. `data_len` counts the checksum byte too; 0 means the answer has no
/// data that is checked.
pub fn check_answer(answer: &[u8], data_len: usize) -> Result<&[u8], CanonError> {
    let (status, data) = match answer {
        [high, low, rest @ ..] => (u16::from_be_bytes([*high, *low]), rest),
        _ => return Err(CanonError::Incomplete),
    };
    if status == Status::Busy.code() {
        return Err(CanonError::Busy);
    }
    if status != Status::Ok.code() {
        return Err(CanonError::Refused(status));
    }
    if data_len == 0 {
        return Ok(data);
    }
    // With its checksum byte at the end, a good packet sums to 0 mod 256.
    if data.len() != data_len || checksum(data) != 0 {
        return Err(CanonError::Damaged);
    }
    data.get(..data_len - 1).ok_or(CanonError::Damaged)
}

/// Data of ACTIVATE; `x` goes in byte 3.
pub fn activate_data(x: u8) -> [u8; SMALL_DATA_LEN] {
    let mut data = [0; SMALL_DATA_LEN];
    data[0] = 1;
    data[3] = x;
    data
}

/// Data of SELECT_SOURCE: the feeder, or the flatbed.
pub fn select_source_data(feeder: bool) -> [u8; SMALL_DATA_LEN] {
    let mut data = [0; SMALL_DATA_LEN];
    data[0] = if feeder { 2 } else { 1 };
    data
}

/// The READ_IMAGE packet that asks for the next image block; `flag` is 0 for the first one.
pub fn block_request(flag: u8) -> [u8; BLOCK_REQUEST_LEN] {
    let mut packet = [0; BLOCK_REQUEST_LEN];
    packet[..2].copy_from_slice(&Cmd::ReadImage.code().to_be_bytes());
    packet[8] = flag;
    packet[10] = 0x06;
    packet
}

/// (info, size) of an image block from its answer. Info is checked with [`is_last_block`].
pub fn parse_block_header(answer: &[u8]) -> Result<(u8, usize), CanonError> {
    let [high, low, info, _, _, _, size_high, size_low, ..] = answer else {
        return Err(CanonError::Incomplete);
    };
    let status = u16::from_be_bytes([*high, *low]);
    match Status::from_code(status) {
        Some(Status::Ok | Status::Failed) => {}
        _ => return Err(CanonError::Refused(status)),
    }
    let size = usize::from(u16::from_be_bytes([*size_high, *size_low]));
    Ok((*info, size))
}

/// True when the info byte of an image block marks the last one.
pub fn is_last_block(info: u8) -> bool {
    info & 0x38 != 0
}

/// Largest bulk read of image data. Python asks for 0x1000 at a time; at 600 dpi colour that
/// many small transfers could not keep up and the scanner stalled its pipe (error 31), so the
/// image data is read in big pieces (`ASAMALAR.md > Bilinen sapmalar`).
const BULK_CHUNK: usize = 0x10000;

/// How many bytes one read of image data asks for when `left` bytes of a block are still to
/// come: up to [`BULK_CHUNK`], otherwise cut like [`read_chunk`].
pub fn bulk_read_chunk(left: usize) -> usize {
    if left >= BULK_CHUNK {
        BULK_CHUNK
    } else if left < MIN_CHUNK {
        left
    } else {
        left - left % MIN_CHUNK
    }
}

/// How many bytes one read asks for when `left` bytes of a block are still to come.
pub fn read_chunk(left: usize) -> usize {
    if left >= MAX_CHUNK {
        MAX_CHUNK
    } else if left < MIN_CHUNK {
        left
    } else {
        left - left % MIN_CHUNK
    }
}
