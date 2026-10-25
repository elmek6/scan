//! Errors of the Canon protocol. A bad answer is one of these values, never a panic.

use std::fmt;

/// Why a Canon command or answer could not be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanonError {
    /// The scanner says it is busy (its head is still going home).
    Busy,
    /// The scanner refused the command; the status it sent is kept.
    Refused(u16),
    /// The answer or the data is shorter than it should be.
    Incomplete,
    /// The checksum or the length of the answer is wrong.
    Damaged,
    /// The size does not fit the packet format.
    TooLarge,
}

impl fmt::Display for CanonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Busy => write!(f, "The scanner is busy."),
            Self::Refused(status) => {
                write!(f, "The scanner refused the command (status {status:04x}).")
            }
            Self::Incomplete => write!(f, "The scanner gave an incomplete answer."),
            Self::Damaged => write!(f, "The scanner answer was damaged (checksum)."),
            Self::TooLarge => write!(f, "The data is too large for a Canon packet."),
        }
    }
}

impl std::error::Error for CanonError {}
