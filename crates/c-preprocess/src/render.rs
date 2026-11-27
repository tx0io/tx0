//! Rendering a unit as text that the C parser can read.

use crate::lex::is_ident_continue;
use crate::token::{DIRECTIVE, Kind, LINE_START, SPACE, punctuator, small};
use crate::{Session, Unit};

/// The tokens of a unit as C text, and where each token starts in it.
///
/// A token that came first on its line starts a new line, `#pragma` and `#ident` lines
/// stand alone, and a space separates tokens that had whitespace between them or would
/// otherwise run together. Lexing the text gives the unit's tokens back.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Rendered {
    pub text: Vec<u8>,
    /// The offset in `text` of each token.
    pub starts: Vec<u32>,
}

impl Rendered {
    /// The index of the token that covers `offset`, or the last before it.
    #[must_use]
    pub fn token_at(&self, offset: u32) -> Option<usize> {
        self.starts.partition_point(|&s| s <= offset).checked_sub(1)
    }
}

/// Whether two tokens written side by side would lex differently.
fn would_join(prev: &[u8], prev_kind: Kind, next: &[u8]) -> bool {
    let (Some(&last), Some(&first)) = (prev.last(), next.first()) else { return false };
    if is_ident_continue(last) && (is_ident_continue(first) || first == b'\'' || first == b'"') {
        return true;
    }
    if prev_kind == Kind::Number {
        // A preprocessing number goes on through letters, digits, dots and signs.
        if is_ident_continue(first) || first == b'.' || first == b'\'' {
            return true;
        }
        if matches!(first, b'+' | b'-') && matches!(last, b'e' | b'E' | b'p' | b'P') {
            return true;
        }
    }
    if last == b'.' && first.is_ascii_digit() {
        return true;
    }
    if last == b'/' && (first == b'/' || first == b'*') {
        return true;
    }
    if prev_kind == Kind::Ident || prev_kind == Kind::Number {
        return false;
    }
    // A punctuator that would grow into a longer one.
    let mut joined = prev.to_vec();
    joined.extend(next.iter().take(3));
    punctuator(&joined, true, true).is_some_and(|(len, _)| len > prev.len())
}

pub(crate) fn render(unit: &Unit, session: &Session) -> Rendered {
    let mut text = Vec::with_capacity(unit.tokens.len() * 5);
    let mut starts = Vec::with_capacity(unit.tokens.len());
    let mut prev: Option<(&[u8], Kind, u8)> = None;
    for t in &unit.tokens {
        let spelling = session.spelling(t.sym);
        if let Some((p, kind, flags)) = prev {
            let directive_edge = (flags & DIRECTIVE != 0) != (t.flags & DIRECTIVE != 0)
                || t.flags & DIRECTIVE != 0 && t.flags & LINE_START != 0;
            // A `#` outside a directive never starts a line, where it would read as one.
            let line_start = t.flags & LINE_START != 0 && (t.kind != Kind::Hash || t.flags & DIRECTIVE != 0);
            if line_start || directive_edge {
                text.push(b'\n');
            } else if t.flags & SPACE != 0 || would_join(p, kind, spelling) {
                text.push(b' ');
            }
        }
        starts.push(small(text.len()));
        text.extend_from_slice(spelling);
        prev = Some((spelling, t.kind, t.flags));
    }
    text.push(b'\n');
    Rendered { text, starts }
}
