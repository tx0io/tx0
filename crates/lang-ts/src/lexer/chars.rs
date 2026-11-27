//! Character classes and byte searches.

use super::unicode;

/// The character starting at `at`, if the bytes there are valid UTF-8.
pub(super) fn decode(text: &[u8], at: usize) -> Option<(char, usize)> {
    let window = &text[at..text.len().min(at + 4)];
    let valid = window.utf8_chunks().next()?.valid();
    let c = valid.chars().next()?;
    Some((c, c.len_utf8()))
}

/// Whether `c` can start an identifier.
pub(super) fn is_id_start(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphabetic() || c == '$' || c == '_'
    } else {
        unicode::contains(unicode::ID_START, c)
    }
}

/// Whether `c` can continue an identifier.
pub(super) fn is_id_continue(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphanumeric() || c == '$' || c == '_'
    } else {
        unicode::contains(unicode::ID_START, c) || unicode::contains(unicode::ID_CONTINUE, c)
    }
}

/// Length of the line terminator at `at`: LF, CR, CR LF, U+2028 or U+2029; zero if there
/// is none.
pub(super) fn line_break_len(text: &[u8], at: usize) -> usize {
    match text.get(at..).unwrap_or_default() {
        [b'\r', b'\n', ..] => 2,
        [b'\n' | b'\r', ..] => 1,
        [0xe2, 0x80, 0xa8 | 0xa9, ..] => 3,
        _ => 0,
    }
}

/// Length of the whitespace character at `at` that is not a line terminator, as the
/// TypeScript compiler counts them; zero if there is none.
pub(super) fn whitespace_len(text: &[u8], at: usize) -> usize {
    match text.get(at..).unwrap_or_default() {
        [b' ' | b'\t' | 0x0b | 0x0c, ..] => 1,
        [0xc2, 0xa0 | 0x85, ..] => 2,
        [0xe1, 0x9a, 0x80, ..]
        | [0xe2, 0x80, 0x80..=0x8b | 0xaf, ..]
        | [0xe2, 0x81, 0x9f, ..]
        | [0xe3, 0x80, 0x80, ..]
        | [0xef, 0xbb, 0xbf, ..] => 3,
        _ => 0,
    }
}

pub(super) fn contains_line_break(text: &[u8]) -> bool {
    text.iter().any(|&b| b == b'\n' || b == b'\r') || text.windows(3).any(|w| line_break_len(w, 0) == 3)
}

/// Offset of the first `first` at or after `from` that is followed by `second`.
pub(super) fn find_pair(text: &[u8], mut from: usize, first: u8, second: u8) -> Option<usize> {
    loop {
        let at = memchr(first, text, from)?;
        if text.get(at + 1) == Some(&second) {
            return Some(at);
        }
        from = at + 1;
    }
}

/// The first `needle` at or after `from`. Comments can be long, so this looks at eight
/// bytes at a time: after XOR with the needle repeated, a matching byte is zero, and
/// `(x - 0x01..) & !x & 0x80..` flags the first zero byte of a word.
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

/// Offset of the next byte after `at` that is not whitespace or inside a comment. Used for
/// short looks ahead in the raw text, so an unterminated comment simply ends the text.
pub(super) fn skip_trivia(text: &[u8], mut at: usize) -> usize {
    while at < text.len() {
        let blank = whitespace_len(text, at).max(line_break_len(text, at));
        if blank > 0 {
            at += blank;
        } else if text[at..].starts_with(b"//") {
            while at < text.len() && line_break_len(text, at) == 0 {
                at += 1;
            }
        } else if text[at..].starts_with(b"/*") {
            at = find_pair(text, at + 2, b'*', b'/').map_or(text.len(), |end| end + 2);
        } else {
            break;
        }
    }
    at
}

/// End of the identifier without escapes that starts at `at`, if one does.
pub(super) fn word(text: &[u8], at: usize) -> Option<usize> {
    let mut end = at;
    while end < text.len() {
        let byte = text[end];
        if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' {
            end += 1;
        } else if byte >= 0x80
            && let Some((c, len)) = decode(text, end)
            && is_id_continue(c)
        {
            end += len;
        } else {
            break;
        }
    }
    let starts = text.get(at).is_some_and(|b| !b.is_ascii_digit());
    (end > at && starts).then_some(end)
}

/// The escape `\uXXXX` or `\u{X...}` at `at`, with its length, if it is well formed.
pub(super) fn identifier_escape(text: &[u8], at: usize) -> Option<(char, usize)> {
    let rest = text.get(at..)?;
    if !rest.starts_with(b"\\u") {
        return None;
    }
    if rest.get(2) == Some(&b'{') {
        let close = rest.iter().skip(3).position(|&b| b == b'}')? + 3;
        let digits = &rest[3..close];
        if digits.is_empty() || digits.len() > 8 {
            return None;
        }
        let value = u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
        return char::from_u32(value).map(|c| (c, close + 1));
    }
    let digits = rest.get(2..6)?;
    if !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let value = u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
    char::from_u32(value).map(|c| (c, 6))
}

/// The spelling of an identifier with its escapes decoded. Malformed escapes are kept.
pub(super) fn unescape_identifier(word: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(word.len());
    let mut at = 0;
    while at < word.len() {
        if let Some((c, len)) = identifier_escape(word, at) {
            let mut buffer = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
            at += len;
        } else {
            out.push(word[at]);
            at += 1;
        }
    }
    out
}
