//! Lines and columns.

use std::fmt;

/// A place in a document. Lines and columns count from 1, columns in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    pub(crate) const START: Self = Self { line: 1, column: 1 };
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}", self.line, self.column)
    }
}

/// Turns byte offsets into positions.
///
/// It remembers the last offset it was asked for, so a sequence of increasing offsets costs
/// time in proportion to the distance covered, and reading a whole document stays linear. An
/// offset before the last one starts again from the beginning.
pub(crate) struct Locator<'a> {
    bytes: &'a [u8],
    offset: usize,
    position: Position,
}

impl<'a> Locator<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0, position: Position::START }
    }

    /// The position of the byte at `offset`, or of the end if `offset` is beyond it. The input
    /// need not be valid UTF-8: every byte that does not continue a sequence starts a
    /// character.
    pub(crate) fn locate(&mut self, offset: usize) -> Position {
        let offset = offset.min(self.bytes.len());
        if offset < self.offset {
            self.offset = 0;
            self.position = Position::START;
        }
        for &byte in &self.bytes[self.offset..offset] {
            if byte == b'\n' {
                self.position.line += 1;
                self.position.column = 1;
            } else if byte & 0xc0 != 0x80 {
                self.position.column += 1;
            }
        }
        self.offset = offset;
        self.position
    }
}
