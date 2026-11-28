//! The binary encoding of summaries.

use std::fmt;

use crate::Summary;

/// Why bytes are not a summary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeError {
    /// The first byte is not [`crate::SUMMARY_VERSION`].
    Version(u8),
    /// The bytes end early.
    Truncated,
    /// A tag, index or length is out of range.
    Invalid,
    /// Bytes are left after the summary.
    Trailing,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(v) => write!(f, "summary encoding version {v} is not supported"),
            Self::Truncated => f.write_str("summary encoding ends early"),
            Self::Invalid => f.write_str("summary encoding is invalid"),
            Self::Trailing => f.write_str("bytes are left after the summary"),
        }
    }
}

impl std::error::Error for DecodeError {}

pub(crate) fn encode(_summary: &Summary) -> Vec<u8> {
    todo!("encoding lands in the next commit")
}

pub(crate) fn decode(_bytes: &[u8]) -> Result<Summary, DecodeError> {
    todo!("decoding lands in the next commit")
}
