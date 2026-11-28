//! Character classes and byte searches.

use tx0_syntax::scan::ByteSet;
pub(super) use tx0_syntax::scan::find_byte as memchr;

use super::unicode;

/// The character starting at `at`, if the bytes there are valid UTF-8.
pub(super) fn decode(text: &[u8], at: usize) -> Option<(char, usize)> {
    let window = &text[at..text.len().min(at + 4)];
    let valid = window.utf8_chunks().next()?.valid();
    let c = valid.chars().next()?;
    Some((c, c.len_utf8()))
}

/// Whether `c`, outside ASCII, can start an identifier.
pub(super) fn is_java_start(c: char) -> bool {
    unicode::contains(unicode::JAVA_START, c)
}

/// Whether `c`, outside ASCII, can continue an identifier.
pub(super) fn is_java_part(c: char) -> bool {
    unicode::contains(unicode::JAVA_PART, c)
}

/// Whether the ASCII byte `byte` can continue an identifier. Control characters other than
/// whitespace are ignored inside identifiers, and so belong to them.
/// The end of the run of ASCII identifier parts that starts at `from`.
pub(super) fn ascii_part_run(text: &[u8], from: usize) -> usize {
    ASCII_PART.run(text, from)
}

static ASCII_PART: ByteSet =
    ByteSet::new(b"_$\x7f", &[(b'a', b'z'), (b'A', b'Z'), (b'0', b'9'), (0x00, 0x08), (0x0e, 0x1b)]);

/// Offset of the first `*` at or after `from` that is followed by `/`.
pub(super) fn comment_end(text: &[u8], mut from: usize) -> Option<usize> {
    loop {
        let at = memchr(b'*', text, from)?;
        if text.get(at + 1) == Some(&b'/') {
            return Some(at);
        }
        from = at + 1;
    }
}

/// End of the line that contains `from`, before its line break.
pub(super) fn line_end(text: &[u8], from: usize) -> usize {
    let rest = &text[from..];
    let newline = memchr(b'\n', rest, 0).unwrap_or(rest.len());
    // A carriage return alone also ends a line; it is rare, so it is looked for only
    // before the next line feed.
    let carriage = rest[..newline].iter().position(|&b| b == b'\r').unwrap_or(newline);
    from + carriage
}
