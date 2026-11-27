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
        starts.extend(
            text.bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| u32::try_from(i + 1).unwrap_or(len)),
        );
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
        let utf16: usize = prefix.chars().map(char::len_utf16).sum();
        Position {
            line: u32::try_from(line).unwrap_or(u32::MAX),
            column_utf8: offset - start,
            column_utf16: u32::try_from(utf16).unwrap_or(u32::MAX),
        }
    }
}
