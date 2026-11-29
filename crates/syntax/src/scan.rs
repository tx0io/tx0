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

/// A table of keywords, built at compile time, that finds the keyword spelled by a word
/// with one hash and one comparison.
///
/// The hash mixes the length and four bytes of the word into an index of a table with 1024
/// slots; the multiplier is searched at compile time so that no two keywords share a slot.
/// The comparison loads the word as two possibly overlapping integers of a size fixed by its
/// length, so that no word, however long, costs a byte-by-byte comparison.
#[derive(Clone, Copy, Debug)]
pub struct Keywords<const K: usize> {
    /// Whether some keyword starts with each byte. Most words that are no keyword, such as
    /// names that start with a capital, are told apart by this alone, without the hash.
    firsts: [bool; 256],
    /// The lengths of the shortest and the longest keyword.
    lengths: (usize, usize),
    /// For each slot, one more than the index of its keyword, or zero.
    slots: [u8; SLOTS],
    words: [KeywordEntry; K],
    multiplier: u64,
}

#[derive(Clone, Copy, Debug)]
struct KeywordEntry {
    head: u64,
    tail: u64,
    len: u8,
    kind: crate::SyntaxKind,
}

const SLOTS: usize = 1024;
/// Longest keyword the table holds.
const LONGEST: usize = 16;

impl<const K: usize> Keywords<K> {
    /// # Panics
    ///
    /// At compile time, if there are more than 255 keywords, a keyword is empty or longer
    /// than 16 bytes, or no multiplier separates them.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub const fn new(list: [(&[u8], crate::SyntaxKind); K]) -> Self {
        assert!(K < 256, "at most 255 keywords");
        let empty = KeywordEntry { head: 0, tail: 0, len: 0, kind: crate::SyntaxKind::EOF };
        let mut words = [empty; K];
        let mut firsts = [false; 256];
        let mut lengths = (LONGEST, 1);
        let mut i = 0;
        while i < K {
            let word = list[i].0;
            assert!(!word.is_empty() && word.len() <= LONGEST, "keywords have 1 to 16 bytes");
            firsts[word[0] as usize] = true;
            if word.len() < lengths.0 {
                lengths.0 = word.len();
            }
            if word.len() > lengths.1 {
                lengths.1 = word.len();
            }
            let (head, tail) = head_tail(word);
            words[i] = KeywordEntry { head, tail, len: word.len() as u8, kind: list[i].1 };
            i += 1;
        }
        let mut multiplier: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut attempts = 0;
        loop {
            let mut slots = [0u8; SLOTS];
            let mut ok = true;
            let mut i = 0;
            while i < K {
                let slot = slot_of(hash_key(list[i].0), multiplier);
                if slots[slot] != 0 {
                    ok = false;
                    break;
                }
                slots[slot] = (i + 1) as u8;
                i += 1;
            }
            if ok {
                return Self { firsts, lengths, slots, words, multiplier };
            }
            attempts += 1;
            assert!(attempts < 100_000, "no multiplier separates the keywords");
            multiplier = multiplier.wrapping_add(0x2545_f491_4f6c_dd1d) | 1;
        }
    }

    /// The kind of the keyword spelled `word`, if it is one.
    #[must_use]
    #[inline]
    pub fn get(&self, word: &[u8]) -> Option<crate::SyntaxKind> {
        let (&first, (shortest, longest)) = (word.first()?, self.lengths);
        if !self.firsts[first as usize] || word.len() < shortest || word.len() > longest {
            return None;
        }
        let index = self.slots[slot_of(hash_key(word), self.multiplier)];
        let entry = self.words.get(usize::from(index).wrapping_sub(1))?;
        let (head, tail) = loaded_head_tail(word);
        (usize::from(entry.len) == word.len() && entry.head == head && entry.tail == tail)
            .then_some(entry.kind)
    }
}

/// The length and four bytes of a nonempty word, as one integer.
#[inline]
const fn hash_key(word: &[u8]) -> u64 {
    let len = word.len();
    (word[0] as u64)
        | (word[len - 1] as u64) << 8
        | (word[len / 2] as u64) << 16
        | (word[len.saturating_sub(2)] as u64) << 24
        | (len as u64) << 32
}

#[inline]
#[allow(clippy::cast_possible_truncation)]
const fn slot_of(key: u64, multiplier: u64) -> usize {
    (key.wrapping_mul(multiplier) >> (64 - SLOTS.trailing_zeros())) as usize
}

/// The first and the last bytes of a word of 1 to 16 bytes, as two integers of the largest
/// size of 1, 2, 4 or 8 bytes that fits the word, so that together they cover it.
#[inline]
const fn head_tail(word: &[u8]) -> (u64, u64) {
    let len = word.len();
    let size = if len >= 8 {
        8
    } else if len >= 4 {
        4
    } else if len >= 2 {
        2
    } else {
        1
    };
    (load_le(word, 0, size), load_le(word, len - size, size))
}

/// [`head_tail`] with whole loads, outside constant evaluation.
#[inline]
fn loaded_head_tail(word: &[u8]) -> (u64, u64) {
    fn load<const N: usize>(bytes: &[u8]) -> [u8; N] {
        bytes.first_chunk::<N>().copied().unwrap_or([0; N])
    }
    let len = word.len();
    match len {
        8.. => (u64::from_le_bytes(load(word)), u64::from_le_bytes(load(&word[len - 8..]))),
        4.. => (u32::from_le_bytes(load(word)).into(), u32::from_le_bytes(load(&word[len - 4..])).into()),
        2.. => (u16::from_le_bytes(load(word)).into(), u16::from_le_bytes(load(&word[len - 2..])).into()),
        _ => (word.first().copied().unwrap_or(0).into(), word.first().copied().unwrap_or(0).into()),
    }
}

/// `size` bytes of `word` from `at` as a little-endian integer.
#[inline]
const fn load_le(word: &[u8], at: usize, size: usize) -> u64 {
    match size {
        8 => u64::from_le_bytes([
            word[at],
            word[at + 1],
            word[at + 2],
            word[at + 3],
            word[at + 4],
            word[at + 5],
            word[at + 6],
            word[at + 7],
        ]),
        4 => u32::from_le_bytes([word[at], word[at + 1], word[at + 2], word[at + 3]]) as u64,
        2 => u16::from_le_bytes([word[at], word[at + 1]]) as u64,
        _ => word[at] as u64,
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
    use super::{ByteSet, Keywords, blank_run, find_any3, find_byte};
    use crate::SyntaxKind;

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
    fn keywords_are_found_and_other_words_are_not() {
        const WORDS: [&[u8]; 9] = [
            b"a",
            b"if",
            b"for",
            b"else",
            b"while",
            b"return",
            b"function",
            b"instanceof",
            b"x_longest_word_17b",
        ];
        static TABLE: Keywords<8> = Keywords::new([
            (b"a", SyntaxKind::new(10)),
            (b"if", SyntaxKind::new(11)),
            (b"for", SyntaxKind::new(12)),
            (b"else", SyntaxKind::new(13)),
            (b"while", SyntaxKind::new(14)),
            (b"return", SyntaxKind::new(15)),
            (b"function", SyntaxKind::new(16)),
            (b"instanceof", SyntaxKind::new(17)),
        ]);
        for (i, word) in WORDS.iter().enumerate().take(8) {
            assert_eq!(TABLE.get(word), Some(SyntaxKind::new(10 + u16::try_from(i).unwrap())));
        }
        for word in
            [&b""[..], b"b", b"i", b"iff", b"fo", b"Else", b"whilst", b"returns", b"functio", WORDS[8]]
        {
            assert_eq!(TABLE.get(word), None, "{}", String::from_utf8_lossy(word));
        }
        // Words that differ only inside, beyond the bytes the hash looks at.
        assert_eq!(TABLE.get(b"funXtion"), None);
        assert_eq!(TABLE.get(b"instXnceof"), None);
    }

    #[test]
    fn sets_hold_their_bytes_and_ranges() {
        let set = ByteSet::new(b" \t", &[(b'0', b'1')]);
        assert!(set.contains(b' ') && set.contains(b'\t') && set.contains(b'1'));
        assert!(!set.contains(b'2') && !set.contains(b'\n'));
    }
}
