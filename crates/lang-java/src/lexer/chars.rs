//! Character classes and byte searches.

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
pub(super) fn is_ascii_part(byte: u8) -> bool {
    ASCII_PART[usize::from(byte)]
}

static ASCII_PART: [bool; 256] = {
    let mut table = [false; 256];
    let mut byte: u8 = 0;
    while byte < 128 {
        table[byte as usize] =
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | 0x00..=0x08 | 0x0e..=0x1b | 0x7f);
        byte += 1;
    }
    table
};

/// The first `needle` at or after `from`. Comments and strings can be long, so this looks
/// at eight bytes at a time: after XOR with the needle repeated, a matching byte is zero,
/// and `(x - 0x01..) & !x & 0x80..` flags the first zero byte of a word.
pub(super) fn memchr(needle: u8, text: &[u8], from: usize) -> Option<usize> {
    const ONES: u64 = u64::from_ne_bytes([0x01; 8]);
    const HIGHS: u64 = u64::from_ne_bytes([0x80; 8]);
    let pattern = ONES * u64::from(needle);
    let rest = text.get(from..)?;
    let (words, tail) = rest.as_chunks::<8>();
    for (index, word) in words.iter().enumerate() {
        let x = u64::from_le_bytes(*word) ^ pattern;
        let zeros = x.wrapping_sub(ONES) & !x & HIGHS;
        if zeros != 0 {
            return Some(from + index * 8 + zeros.trailing_zeros() as usize / 8);
        }
    }
    let base = from + words.len() * 8;
    tail.iter().position(|&byte| byte == needle).map(|i| base + i)
}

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
