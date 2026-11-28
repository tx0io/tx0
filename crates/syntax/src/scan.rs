//! Scanning runs of bytes, for lexers.
//!
//! Identifiers, numbers and blanks are runs of bytes from a small set. Testing each byte
//! against several ranges costs a few compares and branches per byte; a table of the set
//! costs one load. Runs of blanks, which indentation makes long, are scanned eight bytes
//! at a time by [`blank_run`].

/// A set of bytes, as a table indexed by byte.
#[derive(Clone, Copy, Debug)]
pub struct ByteSet([bool; 256]);

impl ByteSet {
    /// The set of the bytes in `bytes` and of the bytes in the inclusive `ranges`.
    #[must_use]
    pub const fn new(bytes: &[u8], ranges: &[(u8, u8)]) -> Self {
        let mut table = [false; 256];
        let mut i = 0;
        while i < bytes.len() {
            table[bytes[i] as usize] = true;
            i += 1;
        }
        let mut r = 0;
        while r < ranges.len() {
            let (low, high) = ranges[r];
            let mut b = low as usize;
            while b <= high as usize {
                table[b] = true;
                b += 1;
            }
            r += 1;
        }
        Self(table)
    }

    /// ASCII letters, digits and `_`, with the bytes of `extra`.
    #[must_use]
    pub const fn word(extra: &[u8]) -> Self {
        let mut set = Self::new(extra, &[(b'a', b'z'), (b'A', b'Z'), (b'0', b'9')]);
        set.0[b'_' as usize] = true;
        set
    }

    #[must_use]
    #[inline]
    pub fn contains(&self, byte: u8) -> bool {
        self.0[byte as usize]
    }

    /// The end of the run of bytes of the set that starts at `from`: the offset of the first
    /// byte at or after `from` that is not in the set, or the length of `text`.
    #[must_use]
    #[inline]
    pub fn run(&self, text: &[u8], from: usize) -> usize {
        let Some(rest) = text.get(from..) else { return text.len() };
        // Most runs are short identifiers, which end within the first word, so the bytes are
        // tested one at a time; each test is a single load from the table.
        rest.iter().position(|&b| !self.0[b as usize]).map_or(text.len(), |i| from + i)
    }
}

/// The end of the run of spaces and tabs that starts at `from`. Indentation makes these
/// runs long, so eight bytes are tested at a time: a byte of the word is a blank when it
/// equals a space or a tab, which [`zero_bytes`] tells exactly for every byte.
#[must_use]
pub fn blank_run(text: &[u8], from: usize) -> usize {
    const SPACES: u64 = u64::from_le_bytes([b' '; 8]);
    const TABS: u64 = u64::from_le_bytes([b'\t'; 8]);
    // Most runs between tokens are a single space, which needs no word.
    match text.get(from..) {
        None => return text.len(),
        Some([]) => return from,
        Some([first, ..]) if *first != b' ' && *first != b'\t' => return from,
        Some([_]) => return from + 1,
        Some([_, second, ..]) if *second != b' ' && *second != b'\t' => return from + 1,
        Some(_) => {}
    }
    let rest = &text[from..];
    let (words, tail) = rest.as_chunks::<8>();
    for (index, word) in words.iter().enumerate() {
        let word = u64::from_le_bytes(*word);
        let blank = zero_bytes(word ^ SPACES) | zero_bytes(word ^ TABS);
        if blank != HIGHS {
            // The lowest byte whose high bit is clear in `blank` is the first other byte.
            let other = !blank & HIGHS;
            return from + index * 8 + (other.trailing_zeros() / 8) as usize;
        }
    }
    let done = from + words.len() * 8;
    done + tail.iter().position(|&b| b != b' ' && b != b'\t').unwrap_or(tail.len())
}

const HIGHS: u64 = u64::from_le_bytes([0x80; 8]);

/// The first of the three `needles` at or after `from`, eight bytes at a time like
/// [`find_byte`]; for line ends, where `\n`, `\r` and the lead byte of U+2028 can end a line.
#[must_use]
pub fn find_any3(needles: [u8; 3], text: &[u8], from: usize) -> Option<usize> {
    const ONES: u64 = u64::from_le_bytes([0x01; 8]);
    let [a, b, c] = needles.map(|n| ONES * u64::from(n));
    let rest = text.get(from..)?;
    let (words, tail) = rest.as_chunks::<8>();
    for (index, word) in words.iter().enumerate() {
        let x = u64::from_le_bytes(*word);
        let found = zero_bytes(x ^ a) | zero_bytes(x ^ b) | zero_bytes(x ^ c);
        if found != 0 {
            return Some(from + index * 8 + found.trailing_zeros() as usize / 8);
        }
    }
    let base = from + words.len() * 8;
    tail.iter().position(|byte| needles.contains(byte)).map(|i| base + i)
}

/// The first `needle` at or after `from`. Comments, strings and lines can be long, so this
/// looks at eight bytes at a time: after XOR with the needle repeated, a matching byte is
/// zero, and `(x - 0x01..) & !x & 0x80..` flags the first zero byte of a word (it can also
/// flag bytes above a zero byte, never below one).
#[must_use]
pub fn find_byte(needle: u8, text: &[u8], from: usize) -> Option<usize> {
    const ONES: u64 = u64::from_le_bytes([0x01; 8]);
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

/// The high bit of each byte of the result is set where that byte of `x` is zero, with no
/// false positives: the low seven bits are added to 0x7f without carrying into the next
/// byte, which sets the high bit of every byte with a nonzero low part.
fn zero_bytes(x: u64) -> u64 {
    const LOWS: u64 = u64::from_le_bytes([0x7f; 8]);
    !(((x & LOWS) + LOWS) | x) & HIGHS
}

#[cfg(test)]
mod tests {
    use super::{ByteSet, blank_run, find_any3, find_byte};

    const WORD: ByteSet = ByteSet::word(b"$");

    #[test]
    fn runs_end_at_the_first_byte_outside_the_set() {
        assert_eq!(WORD.run(b"abc def", 0), 3);
        assert_eq!(WORD.run(b"abc def", 3), 3);
        assert_eq!(WORD.run(b"abc def", 4), 7);
        assert_eq!(WORD.run(b"a_$9Zbcdefghijklmn(", 0), 18);
        assert_eq!(WORD.run(b"abcdefgh", 0), 8);
        assert_eq!(WORD.run(b"abcdefghi.", 0), 9);
        assert_eq!(WORD.run(b"x", 5), 1);
        assert_eq!(WORD.run("é".as_bytes(), 0), 0);
    }

    #[test]
    fn runs_match_a_byte_by_byte_scan_at_every_offset() {
        let text = b"let $value_1 = other.thing+ 12345678901234567890 ;\tfoo_bar_baz_quux(x)";
        for from in 0..=text.len() {
            let expected = text[from..]
                .iter()
                .position(|&b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b'$'))
                .map_or(text.len(), |i| from + i);
            assert_eq!(WORD.run(text, from), expected, "from {from}");
        }
    }

    #[test]
    fn blank_runs_match_a_byte_by_byte_scan_at_every_offset() {
        let text = b"  \t\t        x\t \t\t\t\t\t\t\t\t \n                    \x09\x0b  \xa0    ";
        for from in 0..=text.len() {
            let expected =
                text[from..].iter().position(|&b| b != b' ' && b != b'\t').map_or(text.len(), |i| from + i);
            assert_eq!(blank_run(text, from), expected, "from {from}");
        }
        assert_eq!(blank_run(b"ab", 5), 2);
    }

    #[test]
    fn bytes_are_found_where_a_byte_by_byte_search_finds_them() {
        let text = b"abc\ndefghijklmnop\nqrstuvwxyz0123456789\n\n\xff\x0a";
        for from in 0..=text.len() + 1 {
            let expected =
                text.get(from..).and_then(|rest| rest.iter().position(|&b| b == b'\n')).map(|i| from + i);
            assert_eq!(find_byte(b'\n', text, from), expected, "from {from}");
        }
    }

    #[test]
    fn any_of_three_bytes_is_found_where_a_byte_by_byte_search_finds_it() {
        let text = "a // comment \u{2028} more\r\nnext line\nend of the text here".as_bytes();
        let needles = [b'\n', b'\r', 0xe2];
        for from in 0..=text.len() + 1 {
            let expected = text
                .get(from..)
                .and_then(|rest| rest.iter().position(|b| needles.contains(b)))
                .map(|i| from + i);
            assert_eq!(find_any3(needles, text, from), expected, "from {from}");
        }
    }

    #[test]
    fn sets_hold_their_bytes_and_ranges() {
        let set = ByteSet::new(b" \t", &[(b'0', b'1')]);
        assert!(set.contains(b' ') && set.contains(b'\t') && set.contains(b'1'));
        assert!(!set.contains(b'2') && !set.contains(b'\n'));
    }
}
