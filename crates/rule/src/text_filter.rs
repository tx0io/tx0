//! Whether the text of a file contains a string, answered without a scan of the text for
//! most strings it does not contain.
//!
//! Many rules first ask whether the file mentions a name at all, and skip it if not. Each
//! such question is a scan of the whole text, and a pack asks a hundred of them per file.
//! The filter hashes every three consecutive bytes of the text into a set of bits once; a
//! string with a group of three bytes whose bit is clear cannot occur in the text. Only the
//! strings that pass are searched for, so the answer is always the one a search gives.
//! Several rules often ask for the same string; each search is made once.

use std::cell::RefCell;
use std::collections::HashMap;

/// The three-byte groups of a text, hashed into bits.
#[derive(Debug)]
pub struct TextFilter {
    bits: Vec<u64>,
    /// The number of bits of a hash, the base 2 logarithm of the number of bits.
    shift: u32,
    /// The answers of the searches made so far.
    searched: RefCell<HashMap<Box<str>, bool>>,
}

impl TextFilter {
    /// The filter of `text`, with about eight bits per byte of text, between 2^12 and 2^23.
    #[must_use]
    pub fn new(text: &[u8]) -> Self {
        let wanted = text.len().saturating_mul(8).clamp(1 << 12, 1 << 23);
        let log = usize::BITS - (wanted - 1).leading_zeros();
        let mut filter =
            Self { bits: vec![0; (1usize << log) / 64], shift: 32 - log, searched: RefCell::default() };
        for group in text.windows(3) {
            let at = filter.slot(group);
            filter.bits[at / 64] |= 1 << (at % 64);
        }
        filter
    }

    fn slot(&self, group: &[u8]) -> usize {
        let key = u32::from(group[0]) | u32::from(group[1]) << 8 | u32::from(group[2]) << 16;
        (key.wrapping_mul(0x9E37_79B1) >> self.shift) as usize
    }

    /// Whether `text`, the text the filter was made of, contains `needle`.
    #[must_use]
    pub fn contains(&self, text: &str, needle: &str) -> bool {
        let bytes = needle.as_bytes();
        if bytes.len() >= 3
            && bytes.windows(3).any(|group| {
                let at = self.slot(group);
                self.bits[at / 64] & (1 << (at % 64)) == 0
            })
        {
            return false;
        }
        if let Some(&known) = self.searched.borrow().get(needle) {
            return known;
        }
        let found = text.contains(needle);
        self.searched.borrow_mut().insert(needle.into(), found);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::TextFilter;
    use tx0_testkit::{Rng, for_each_seed};

    #[test]
    fn agrees_with_a_search() {
        for_each_seed(300, |seed| {
            let mut rng = Rng::new(seed);
            let alphabet = b"abcdeAB_ (.)";
            let word = |rng: &mut Rng, max: usize| -> String {
                (0..=rng.index(max)).map(|_| char::from(*rng.pick(alphabet))).collect()
            };
            let text = word(&mut rng, 400);
            let filter = TextFilter::new(text.as_bytes());
            for _ in 0..50 {
                let needle = word(&mut rng, 6);
                assert_eq!(filter.contains(&text, &needle), text.contains(&needle), "{needle:?} in {text:?}");
            }
            assert!(filter.contains(&text, &text));
        });
    }
}
