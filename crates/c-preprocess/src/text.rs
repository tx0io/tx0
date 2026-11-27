//! Character-level helpers: UTF-8 and universal character names in identifiers, and
//! trigraphs.

use std::sync::Arc;

/// The code point of the UTF-8 sequence at `i` and its length, if it is a valid one of
/// two to four bytes.
pub(crate) fn utf8_char(text: &[u8], i: usize) -> Option<(u32, usize)> {
    let b0 = *text.get(i)?;
    let (len, min, init) = match b0 {
        0xC2..=0xDF => (2, 0x80, u32::from(b0 & 0x1F)),
        0xE0..=0xEF => (3, 0x800, u32::from(b0 & 0x0F)),
        0xF0..=0xF4 => (4, 0x1_0000, u32::from(b0 & 0x07)),
        _ => return None,
    };
    let mut c = init;
    for k in 1..len {
        let b = *text.get(i + k)?;
        if b & 0xC0 != 0x80 {
            return None;
        }
        c = (c << 6) | u32::from(b & 0x3F);
    }
    (c >= min && c <= 0x10_FFFF && !(0xD800..=0xDFFF).contains(&c)).then_some((c, len))
}

/// The ranges of characters allowed in identifiers by annex D of C11, which GCC accepts in
/// every mode that has extended identifiers.
const IDENTIFIER_RANGES: &[(u32, u32)] = &[
    (0x00A8, 0x00A8),
    (0x00AA, 0x00AA),
    (0x00AD, 0x00AD),
    (0x00AF, 0x00AF),
    (0x00B2, 0x00B5),
    (0x00B7, 0x00BA),
    (0x00BC, 0x00BE),
    (0x00C0, 0x00D6),
    (0x00D8, 0x00F6),
    (0x00F8, 0x00FF),
    (0x0100, 0x167F),
    (0x1681, 0x180D),
    (0x180F, 0x1FFF),
    (0x200B, 0x200D),
    (0x202A, 0x202E),
    (0x203F, 0x2040),
    (0x2054, 0x2054),
    (0x2060, 0x206F),
    (0x2070, 0x218F),
    (0x2460, 0x24FF),
    (0x2776, 0x2793),
    (0x2C00, 0x2DFF),
    (0x2E80, 0x2FFF),
    (0x3004, 0x3007),
    (0x3021, 0x302F),
    (0x3031, 0x303F),
    (0x3040, 0xD7FF),
    (0xF900, 0xFD3D),
    (0xFD40, 0xFDCF),
    (0xFDF0, 0xFE44),
    (0xFE47, 0xFFFD),
];

/// Whether the character may appear in an identifier: annex D of C11, whose planes from 1
/// to 14 are allowed up to their last two code points.
pub(crate) fn identifier_char(c: u32) -> bool {
    if c >= 0x1_0000 {
        return c <= 0xE_FFFF && c & 0xFFFF <= 0xFFFD;
    }
    let at = IDENTIFIER_RANGES.partition_point(|&(_, last)| last < c);
    IDENTIFIER_RANGES.get(at).is_some_and(|&(first, _)| first <= c)
}

/// The spelling GCC gives an identifier with characters outside ASCII, which every
/// spelling of the same identifier shares: each such character as `\U` and eight
/// lowercase hexadecimal digits, whether it was written as a universal character name or
/// in UTF-8. `raw` has no line splices.
pub(crate) fn canonical_identifier(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 8);
    let mut i = 0;
    while i < raw.len() {
        let b = raw[i];
        let (c, len) = if b == b'\\' {
            if let Some(v) = ucn_value(raw, i) {
                v
            } else {
                out.push(b);
                i += 1;
                continue;
            }
        } else if b >= 0x80 {
            utf8_char(raw, i).unwrap_or((u32::from(b), 1))
        } else {
            (u32::from(b), 1)
        };
        if c < 0x80 {
            out.push(u8::try_from(c).unwrap_or(b'?'));
        } else {
            out.extend_from_slice(format!("\\U{c:08x}").as_bytes());
        }
        i += len;
    }
    out
}

/// The value and length of the universal character name `\uXXXX` or `\UXXXXXXXX` at `i`.
fn ucn_value(text: &[u8], i: usize) -> Option<(u32, usize)> {
    let digits = match text.get(i + 1)? {
        b'u' => 4,
        b'U' => 8,
        _ => return None,
    };
    let hex = text.get(i + 2..i + 2 + digits)?;
    let value = u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
    Some((value, digits + 2))
}

/// The character a trigraph `??x` stands for.
pub(crate) fn trigraph(x: u8) -> Option<u8> {
    Some(match x {
        b'=' => b'#',
        b'(' => b'[',
        b')' => b']',
        b'/' => b'\\',
        b'\'' => b'^',
        b'<' => b'{',
        b'!' => b'|',
        b'>' => b'}',
        b'-' => b'~',
        _ => return None,
    })
}

/// Whether some byte of the word is `?`.
#[inline]
fn has_question_mark(word: u64) -> bool {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGHS: u64 = 0x8080_8080_8080_8080;
    let x = word ^ (ONES * u64::from(b'?'));
    x.wrapping_sub(ONES) & !x & HIGHS != 0
}

/// The offsets of the trigraphs in `text`, comments included.
pub(crate) fn trigraphs(text: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let (chunks, _) = text.as_chunks::<8>();
    for (n, chunk) in chunks.iter().enumerate() {
        if !has_question_mark(u64::from_le_bytes(*chunk)) {
            continue;
        }
        for i in n * 8..n * 8 + 8 {
            push_trigraph(text, i, &mut out);
        }
    }
    for i in chunks.len() * 8..text.len() {
        push_trigraph(text, i, &mut out);
    }
    out
}

#[inline]
fn push_trigraph(text: &[u8], i: usize, out: &mut Vec<u32>) {
    // In `???=`, the trigraph is the last three characters.
    if text[i] == b'?'
        && text.get(i + 1) == Some(&b'?')
        && text.get(i + 2).copied().and_then(trigraph).is_some()
        && out.last().is_none_or(|&last| last as usize + 3 <= i)
    {
        out.push(crate::token::small(i));
    }
}

/// `text` with each trigraph replaced, at the same length: `??x` becomes the character it
/// stands for followed by a line splice. The lexer removes splices wherever they stand,
/// so tokens read the replaced characters and keep their offsets in the original text.
/// `??/` becomes the splice followed by the backslash instead, so that a backslash
/// before a line break still splices.
pub(crate) fn replace_trigraphs(text: &Arc<[u8]>, sites: &[u32]) -> Arc<[u8]> {
    if sites.is_empty() {
        return text.clone();
    }
    let mut out = text.to_vec();
    for &at in sites {
        let at = at as usize;
        let c = trigraph(text[at + 2]).unwrap_or(b'?');
        let replaced = if c == b'\\' { [b'\\', b'\n', c] } else { [c, b'\\', b'\n'] };
        out[at..at + 3].copy_from_slice(&replaced);
    }
    out.into()
}

/// The trigraphs of `text` outside comments, where GCC warns about them when they are not
/// replaced. A `??/` at the end of a line comment counts, since it would continue the
/// comment.
pub(crate) fn trigraphs_outside_comments(text: &[u8], sites: &[u32], line_comments: bool) -> Vec<u32> {
    let mut out = Vec::new();
    let mut next = sites.iter().copied().peekable();
    let mut i = 0;
    while let Some(&site) = next.peek() {
        let site = site as usize;
        if i >= site {
            out.push(crate::token::small(site));
            next.next();
            i = site + 3;
            continue;
        }
        match text[i] {
            b'/' if text.get(i + 1) == Some(&b'*') => {
                let end = text[i + 2..].windows(2).position(|w| w == b"*/").map_or(text.len(), |p| i + p + 4);
                while next.peek().is_some_and(|&s| (s as usize) < end) {
                    next.next();
                }
                i = end;
            }
            b'/' if line_comments && text.get(i + 1) == Some(&b'/') => {
                let end = text[i..].iter().position(|&b| b == b'\n').map_or(text.len(), |p| i + p);
                while let Some(&s) = next.peek().filter(|&&s| (s as usize) < end) {
                    let s = s as usize;
                    let rest = &text[s + 3..end];
                    if text[s + 2] == b'/' && rest.iter().all(|&b| matches!(b, b' ' | b'\t' | b'\r')) {
                        out.push(crate::token::small(s));
                    }
                    next.next();
                }
                i = end;
            }
            q @ (b'"' | b'\'') => {
                // Literals are skipped as a whole; trigraphs inside them count.
                let mut j = i + 1;
                while j < text.len() && text[j] != q && text[j] != b'\n' {
                    while next.peek().is_some_and(|&s| s as usize == j) {
                        out.push(crate::token::small(j));
                        next.next();
                    }
                    j += if text[j] == b'\\' { 2 } else { 1 };
                }
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_and_identifier_characters() {
        assert_eq!(utf8_char("Á".as_bytes(), 0), Some((0xC1, 2)));
        assert_eq!(utf8_char("€".as_bytes(), 0), Some((0x20AC, 3)));
        assert_eq!(utf8_char(b"\xff", 0), None);
        assert_eq!(utf8_char(b"\xc0\x81", 0), None);
        assert!(identifier_char(0xC1));
        assert!(identifier_char(0x20AC));
        assert!(!identifier_char(0xA0));
        assert!(!identifier_char(0xD7));
        assert!(identifier_char(0x1_F600));
        assert!(!identifier_char(0x1_FFFE));
    }

    #[test]
    fn identifiers_have_one_spelling() {
        let canonical = b"x\\U000000c1y".to_vec();
        assert_eq!(canonical_identifier("xÁy".as_bytes()), canonical);
        assert_eq!(canonical_identifier(b"x\\u00C1y"), canonical);
        assert_eq!(canonical_identifier(b"x\\U000000c1y"), canonical);
    }

    #[test]
    fn trigraphs_are_found_and_replaced_in_place() {
        let text: Arc<[u8]> = Arc::from(&b"a ??= ???( ?? ??/\n"[..]);
        let sites = trigraphs(&text);
        assert_eq!(sites, vec![2, 7, 14]);
        let replaced = replace_trigraphs(&text, &sites);
        assert_eq!(&*replaced, b"a #\\\n ?[\\\n ?? \\\n\\\n");
        let long: Vec<u8> = b"0123456789abcdef??-".to_vec();
        assert_eq!(trigraphs(&long), vec![16]);
    }

    #[test]
    fn trigraphs_in_comments_are_not_warned_about() {
        let text = b"/* ??= */ x ??( // ??)\n// ??/  \n\"??!\"";
        let sites = trigraphs(text);
        assert_eq!(sites.len(), 5);
        assert_eq!(trigraphs_outside_comments(text, &sites, true), vec![12, 26, 33]);
    }
}
