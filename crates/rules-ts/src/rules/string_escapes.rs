//! The escape sequences of string and template literals, as the rules about them read
//! them.

/// An escape sequence in the body of a literal: where its backslash is, and the character
/// after it.
pub(super) struct Escape {
    pub(super) at: usize,
    pub(super) next: char,
    /// The character after `next`, if any.
    pub(super) after: Option<char>,
}

/// The escape sequences in the text of a literal, given with its delimiters. A backslash
/// that is itself escaped starts no sequence.
pub(super) fn escapes(text: &str) -> Vec<Escape> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if c != '\\' {
            continue;
        }
        let Some((_, next)) = chars.next() else { break };
        out.push(Escape { at, next, after: chars.peek().map(|(_, c)| *c) });
    }
    out
}
