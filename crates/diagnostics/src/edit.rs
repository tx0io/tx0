use std::fmt;

use crate::Edit;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    /// An edit reaches past the end of the text.
    OutOfBounds { start: u32, end: u32, len: usize },
    /// An edit starts or ends inside a UTF-8 sequence.
    NotOnCharBoundary(u32),
    /// Two edits touch the same bytes, or insert at the same position.
    Overlap { first: (u32, u32), second: (u32, u32) },
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { start, end, len } => {
                write!(f, "edit {start}..{end} is outside a text of {len} bytes")
            }
            Self::NotOnCharBoundary(at) => write!(f, "offset {at} is inside a character"),
            Self::Overlap { first, second } => {
                write!(f, "edits {}..{} and {}..{} overlap", first.0, first.1, second.0, second.1)
            }
        }
    }
}

impl std::error::Error for EditError {}

/// Applies edits to `text`. The edits may come in any order; they are applied as if all at
/// once, against the original offsets.
///
/// Edits must not overlap. Two insertions at the same offset are rejected as well, because
/// their order would be a guess.
///
/// # Errors
///
/// If an edit is out of bounds, splits a character, or overlaps another.
pub fn apply_edits(text: &str, edits: &[Edit]) -> Result<String, EditError> {
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    sorted.sort_by_key(|e| (e.span.start, e.span.end));
    for edit in &sorted {
        let (start, end) = (edit.span.start as usize, edit.span.end as usize);
        if end > text.len() {
            return Err(EditError::OutOfBounds {
                start: edit.span.start,
                end: edit.span.end,
                len: text.len(),
            });
        }
        for offset in [start, end] {
            if !text.is_char_boundary(offset) {
                return Err(EditError::NotOnCharBoundary(u32::try_from(offset).unwrap_or(u32::MAX)));
            }
        }
    }
    for pair in sorted.windows(2) {
        let (a, b) = (pair[0].span, pair[1].span);
        if b.start < a.end || (a.start == b.start && (a.is_empty() || b.is_empty())) {
            return Err(EditError::Overlap { first: (a.start, a.end), second: (b.start, b.end) });
        }
    }
    let growth: usize = sorted.iter().map(|e| e.replacement.len()).sum();
    let mut out = String::with_capacity(text.len() + growth);
    let mut at = 0;
    for edit in sorted {
        out.push_str(&text[at..edit.span.start as usize]);
        out.push_str(&edit.replacement);
        at = edit.span.end as usize;
    }
    out.push_str(&text[at..]);
    Ok(out)
}
