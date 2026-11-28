//! Character classes and byte searches.

/// The character starting at `at`, if the bytes there are valid UTF-8.
pub(super) fn decode(text: &[u8], at: usize) -> Option<(char, usize)> {
    let window = &text[at..text.len().min(at + 4)];
    let valid = window.utf8_chunks().next()?.valid();
    let c = valid.chars().next()?;
    Some((c, c.len_utf8()))
}

/// Whether `c`, outside ASCII, can start an identifier: a letter, as the standard library
/// classifies them, which covers the letter categories the language names.
pub(super) fn is_ident_start(c: char) -> bool {
    c.is_alphabetic()
}

/// Whether `c`, outside ASCII, can continue an identifier: a letter or digit, a combining
/// mark, or one of the formatting characters that join others.
pub(super) fn is_ident_part(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(
            u32::from(c),
            0x0300..=0x036f | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff | 0x20d0..=0x20ff | 0xfe20..=0xfe2f
                | 0x200c | 0x200d | 0x203f | 0x2040 | 0xfe33 | 0xfe34 | 0xfe4d..=0xfe4f | 0xff3f
        )
}

/// Whether `c`, outside ASCII, is whitespace or a line break.
pub(super) fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// Whether the ASCII byte can continue an identifier.
pub(super) fn is_ascii_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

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

/// Start of the line after the one that contains `from`, or the end of the text.
pub(super) fn next_line(text: &[u8], from: usize) -> usize {
    let end = line_end(text, from);
    match (text.get(end), text.get(end + 1)) {
        (Some(b'\r'), Some(b'\n')) => end + 2,
        (Some(_), _) => end + 1,
        (None, _) => end,
    }
}

/// The length of the run of `byte` starting at `at`.
pub(super) fn run_of(text: &[u8], at: usize, byte: u8) -> usize {
    text[at.min(text.len())..].iter().take_while(|&&b| b == byte).count()
}
