//! Errors from reading a document and from reading values out of it.

use std::fmt;

use crate::Position;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// The input is not UTF-8.
    InvalidUtf8,
    UnexpectedEnd,
    UnexpectedCharacter,
    /// A control character where TOML allows none, including a carriage return that is not
    /// followed by a line feed.
    ControlCharacter,
    InvalidEscape,
    InvalidNumber,
    InvalidDatetime,
    /// An integer that does not fit in 64 bits or in the type asked for, or a float too large
    /// for 64 bits.
    OutOfRange,
    /// A key given a value twice.
    DuplicateKey,
    /// A table or array defined in a way that its earlier definition does not allow.
    Redefinition,
    /// Tables and arrays nested deeper than [`MAX_DEPTH`](crate::MAX_DEPTH).
    TooDeep,
    /// A key or array index looked up in a document is not there.
    Missing,
    /// A value looked up in a document has another type than the one asked for.
    WrongType,
    /// A path given to a lookup is not a valid path.
    InvalidPath,
}

/// What went wrong and where.
///
/// Errors from [`parse`](crate::parse) always have a position. Errors from looking up values
/// have the position of the value concerned, or none when the problem concerns the document as
/// a whole, as for a key missing at the top level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    position: Option<Position>,
    message: String,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, position: Option<Position>, message: String) -> Self {
        Self { kind, position, message }
    }

    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    #[must_use]
    pub fn position(&self) -> Option<Position> {
        self.position
    }

    /// The description, without the position.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)?;
        match self.position {
            Some(position) => write!(f, " at {position}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for Error {}

/// An error found while reading, at a byte offset. It becomes an [`Error`] once, at the end,
/// when the offset is turned into a position.
#[derive(Debug)]
pub(crate) struct Fault {
    pub(crate) kind: ErrorKind,
    pub(crate) at: usize,
    pub(crate) message: String,
}

impl Fault {
    pub(crate) fn new(kind: ErrorKind, at: usize, message: impl Into<String>) -> Self {
        Self { kind, at, message: message.into() }
    }
}

pub(crate) type Scan<T> = Result<T, Fault>;
