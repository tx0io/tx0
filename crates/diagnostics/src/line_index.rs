/// Converts byte offsets into lines and columns.
///
/// Lines end at `\n`; a `\r` before it belongs to the line. Columns are counted in UTF-8
/// bytes, which is what offsets are, and in UTF-16 code units, which is what editors and
/// SARIF use. Lines and columns are zero-based here and converted by each output format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineIndex {
    starts: Vec<u32>,
    len: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: u32,
    pub column_utf8: u32,
    pub column_utf16: u32,
}

impl LineIndex {
    /// # Panics
    ///
    /// If the text is 4 GiB or longer.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let len = u32::try_from(text.len()).expect("texts are shorter than 4 GiB");
        let mut starts = vec![0];
        // Searching for a character uses the vectorized byte search of the standard library.
        starts.extend(text.match_indices('\n').map(|(i, _)| u32::try_from(i + 1).unwrap_or(len)));
        Self { starts, len }
    }

    #[must_use]
    pub fn line_count(&self) -> u32 {
        u32::try_from(self.starts.len()).unwrap_or(u32::MAX)
    }

    /// Byte range of a line, without its `\n`.
    #[must_use]
    pub fn line_range(&self, line: u32) -> Option<(u32, u32)> {
        let start = *self.starts.get(line as usize)?;
        let end = self.starts.get(line as usize + 1).map_or(self.len, |next| next - 1);
        Some((start, end))
    }

    /// Line and column in UTF-8 bytes of a byte offset, which need not look at the text.
    /// Offsets past the end are clamped to it.
    #[must_use]
    pub fn line_column(&self, offset: u32) -> (u32, u32) {
        let offset = offset.min(self.len);
        let line = self.starts.partition_point(|&start| start <= offset) - 1;
        (u32::try_from(line).unwrap_or(u32::MAX), offset - self.starts[line])
    }

    /// Position of a byte offset in `text`, which must be the text this index was built
    /// from. Offsets past the end are clamped to it.
    #[must_use]
    pub fn position(&self, text: &str, offset: u32) -> Position {
        let offset = offset.min(self.len);
        let line = self.starts.partition_point(|&start| start <= offset) - 1;
        let start = self.starts[line];
        let prefix = text.get(start as usize..offset as usize).unwrap_or("");
        Position {
            line: u32::try_from(line).unwrap_or(u32::MAX),
            column_utf8: offset - start,
            column_utf16: u32::try_from(utf16_len(prefix)).unwrap_or(u32::MAX),
        }
    }
}

/// The length of a text in UTF-16 code units. Every character is one unit, except those of
/// four bytes in UTF-8, which are two; so the units are the bytes that do not continue a
/// character, plus the first bytes of four-byte characters. Counting bytes rather than
/// decoding characters keeps positions on the long lines of minified code cheap.
fn utf16_len(text: &str) -> usize {
    if text.is_ascii() {
        return text.len();
    }
    text.bytes().map(|b| usize::from(b & 0xc0 != 0x80) + usize::from(b >= 0xf0)).sum()
}

/// The positions of `offsets` in `text`, as [`LineIndex::position`] gives them, in one pass
/// and without an index of every line: for a large file with few findings, this is what an
/// output needs. The result is sorted by offset, without repeats.
#[must_use]
pub fn positions_of(text: &str, offsets: &[u32]) -> Vec<(u32, Position)> {
    let mut wanted = offsets.to_vec();
    wanted.sort_unstable();
    wanted.dedup();
    let bytes = text.as_bytes();
    let len = u32::try_from(text.len()).unwrap_or(u32::MAX);
    let (mut at, mut line, mut line_start) = (0usize, 0u32, 0usize);
    // The UTF-16 column at the last offset, which the next offset on the same line counts
    // on from, so that many offsets on one long line cost one pass over it.
    let mut column: Option<(usize, usize, usize)> = None;
    wanted
        .into_iter()
        .map(|offset| {
            let clamped = offset.min(len) as usize;
            for (i, _) in bytes[at..clamped].iter().enumerate().filter(|(_, b)| **b == b'\n') {
                line += 1;
                line_start = at + i + 1;
            }
            at = clamped;
            let utf16 = match text.get(line_start..clamped) {
                None => 0,
                Some(prefix) => {
                    let utf16 = match column {
                        Some((start, from, units)) if start == line_start => {
                            units + text.get(from..clamped).map_or(0, utf16_len)
                        }
                        _ => utf16_len(prefix),
                    };
                    column = Some((line_start, clamped, utf16));
                    utf16
                }
            };
            let position = Position {
                line,
                column_utf8: u32::try_from(clamped - line_start).unwrap_or(u32::MAX),
                column_utf16: u32::try_from(utf16).unwrap_or(u32::MAX),
            };
            (offset, position)
        })
        .collect()
}
