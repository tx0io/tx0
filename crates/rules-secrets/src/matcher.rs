//! Finding many literal strings in one pass over a text.
//!
//! The matcher is an Aho-Corasick automaton compiled into a table: one row per state and one
//! column per class of bytes, where bytes that occur in no pattern share a single class. A
//! search looks up one cell per byte of the text and reports every pattern that ends at a
//! byte, overlapping ones included. Patterns and text are compared without regard to ASCII
//! case; callers check the case of what they need to.
//!
//! The search reads every byte of every file the overlay checks, so its loop is kept short:
//! a cell holds the offset of the next state's row rather than its number, and a bit that
//! says whether any pattern ends there, so a byte costs two loads, an addition and a test.
//!
//! Each of those loads needs the state the one before it found, so a single walk waits for
//! memory at every byte. A longer text is cut into a few parts that are walked side by
//! side, each from a little before its start so that it reaches its first byte in the state
//! a single walk would have; the processor overlaps their loads.

use std::collections::VecDeque;

/// A compiled set of patterns.
#[derive(Debug)]
pub(crate) struct Matcher {
    /// The class of each byte, with uppercase ASCII folded onto lowercase.
    classes: [u8; 256],
    /// Number of classes, the width of a row of `next`.
    width: usize,
    /// `next[row + class]`, for the row of a state, is the row of the state after reading a
    /// byte of `class`, with [`ENDS`] set if a pattern ends in that state. The row of state
    /// `s` starts at `s * width`.
    next: Vec<u32>,
    /// `outputs[out_start[s]..out_start[s + 1]]` are the patterns that end in state `s`.
    out_start: Vec<u32>,
    outputs: Vec<u32>,
    /// The length of each pattern.
    lengths: Vec<u32>,
    /// The length of the longest pattern, the most bytes a state remembers.
    longest: usize,
}

/// The bit of a cell of the table that says a pattern ends in the state it leads to.
const ENDS: u32 = 1 << 31;

/// The number of parts of a text that are walked side by side.
const PARTS: usize = 4;

/// Texts shorter than this are walked in one part.
const SHORT: usize = 1024;

/// A pattern found in a text: which one, and the offset just after its last byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hit {
    pub(crate) pattern: u32,
    pub(crate) end: usize,
}

impl Hit {
    pub(crate) fn start(self, matcher: &Matcher) -> usize {
        self.end - matcher.lengths[self.pattern as usize] as usize
    }
}

impl Matcher {
    /// Compiles `patterns`, which must not be empty strings.
    pub(crate) fn new(patterns: &[&[u8]]) -> Self {
        let mut classes = [0u8; 256];
        let mut width = 1usize;
        for pattern in patterns {
            for &byte in *pattern {
                let byte = byte.to_ascii_lowercase();
                if classes[usize::from(byte)] == 0 {
                    classes[usize::from(byte)] = u8::try_from(width).expect("fewer than 256 classes");
                    width += 1;
                }
            }
        }
        for upper in b'A'..=b'Z' {
            classes[usize::from(upper)] = classes[usize::from(upper.to_ascii_lowercase())];
        }

        // The trie, with transitions in a dense table that grows by one row per state.
        let mut next: Vec<u32> = vec![u32::MAX; width];
        let mut ends: Vec<Vec<u32>> = vec![Vec::new()];
        for (index, pattern) in patterns.iter().enumerate() {
            assert!(!pattern.is_empty(), "patterns are not empty");
            let mut state = 0usize;
            for &byte in *pattern {
                let cell = state * width + usize::from(classes[usize::from(byte)]);
                if next[cell] == u32::MAX {
                    next[cell] = u32::try_from(ends.len()).expect("fewer than 2^32 states");
                    next.extend(std::iter::repeat_n(u32::MAX, width));
                    ends.push(Vec::new());
                }
                state = next[cell] as usize;
            }
            ends[state].push(u32::try_from(index).expect("fewer than 2^32 patterns"));
        }

        // Breadth first: each state's failure state is known before its children need it,
        // so missing transitions can be filled from it, and its outputs merged in.
        let states = ends.len();
        let mut fail = vec![0usize; states];
        let mut queue = VecDeque::new();
        for cell in &mut next[..width] {
            match *cell {
                u32::MAX => *cell = 0,
                child => queue.push_back(child as usize),
            }
        }
        while let Some(state) = queue.pop_front() {
            let inherited = ends[fail[state]].clone();
            ends[state].extend(inherited);
            for class in 0..width {
                let cell = state * width + class;
                let through_fail = next[fail[state] * width + class];
                match next[cell] {
                    u32::MAX => next[cell] = through_fail,
                    child => {
                        fail[child as usize] = through_fail as usize;
                        queue.push_back(child as usize);
                    }
                }
            }
        }

        // Rows instead of state numbers, with the bit for states where patterns end.
        let width32 = u32::try_from(width).expect("fewer than 2^32 classes");
        assert!(states * width < ENDS as usize, "the table fits below the bit for ends");
        for cell in &mut next {
            let target = *cell as usize;
            *cell *= width32;
            if !ends[target].is_empty() {
                *cell |= ENDS;
            }
        }

        let mut out_start = Vec::with_capacity(states + 1);
        let mut outputs = Vec::new();
        for mut found in ends {
            out_start.push(u32::try_from(outputs.len()).expect("fewer than 2^32 outputs"));
            found.sort_unstable();
            found.dedup();
            outputs.extend(found);
        }
        out_start.push(u32::try_from(outputs.len()).expect("fewer than 2^32 outputs"));
        let lengths = patterns.iter().map(|p| u32::try_from(p.len()).expect("short patterns")).collect();
        let longest = patterns.iter().map(|p| p.len()).max().unwrap_or(0);
        Self { classes, width, next, out_start, outputs, lengths, longest }
    }

    /// Calls `found` for every occurrence of every pattern in `text`. The hits of each part
    /// of the text come in the order of their ends and, for equal ends, of the patterns; the
    /// parts are interleaved.
    #[cfg(test)]
    pub(crate) fn find(&self, text: &[u8], found: impl FnMut(Hit)) {
        self.find_from(text, 0, found);
    }

    /// [`Matcher::find`] from the offset `from` on, as if the text started there.
    pub(crate) fn find_from(&self, text: &[u8], from: usize, mut found: impl FnMut(Hit)) {
        let len = text.len().saturating_sub(from);
        if len < SHORT.max(self.longest * PARTS) {
            self.walk(text, from, 0, from, &mut found);
            return;
        }
        // Part `k` reports the hits that end after `bounds[k]` and up to `bounds[k + 1]`. It
        // starts reading `longest` bytes earlier: a state stands for at most that many of
        // the last bytes read, so by `bounds[k]` it is the state of a walk from `from`.
        let size = len / PARTS;
        let bounds: [usize; PARTS + 1] =
            std::array::from_fn(|k| if k == PARTS { text.len() } else { from + k * size });
        let starts: [usize; PARTS] =
            std::array::from_fn(|k| bounds[k].saturating_sub(self.longest).max(from));
        let together = (0..PARTS).map(|k| bounds[k + 1] - starts[k]).min().unwrap_or(0);
        let (next, classes) = (self.next.as_slice(), &self.classes);
        let mut rows = [0usize; PARTS];
        for step in 0..together {
            for k in 0..PARTS {
                let at = starts[k] + step;
                let cell = next[rows[k] + usize::from(classes[usize::from(text[at])])];
                rows[k] = (cell & !ENDS) as usize;
                if cell & ENDS != 0 && at >= bounds[k] {
                    self.report(cell, at + 1, &mut found);
                }
            }
        }
        for k in 0..PARTS {
            let cell = u32::try_from(rows[k]).unwrap_or(0);
            self.walk(&text[..bounds[k + 1]], starts[k] + together, cell, bounds[k], &mut found);
        }
    }

    /// Walks `text` from `at` on in the state of `cell`, reporting the hits that end after
    /// `after`.
    fn walk(&self, text: &[u8], mut at: usize, mut cell: u32, after: usize, found: &mut impl FnMut(Hit)) {
        while at < text.len() {
            (at, cell) = self.run(text, at, cell);
            if cell & ENDS != 0 && at > after {
                self.report(cell, at, found);
            }
        }
    }

    /// Reports the patterns that end in the state `cell` leads to, at the offset `end`.
    fn report(&self, cell: u32, end: usize, found: &mut impl FnMut(Hit)) {
        let state = (cell & !ENDS) as usize / self.width;
        let (start, last) = (self.out_start[state] as usize, self.out_start[state + 1] as usize);
        for &pattern in &self.outputs[start..last] {
            found(Hit { pattern, end });
        }
    }

    /// Reads `text` from `at` in the state of `cell` until a pattern ends or the text does,
    /// and gives the offset after the last byte read and the cell of the state it is in. Kept
    /// apart from what is done with the patterns found, so that the loop keeps everything in
    /// registers.
    #[inline(never)]
    fn run(&self, text: &[u8], mut at: usize, cell: u32) -> (usize, u32) {
        let (next, classes) = (self.next.as_slice(), &self.classes);
        let mut row = (cell & !ENDS) as usize;
        while let Some(&byte) = text.get(at) {
            let cell = next[row + usize::from(classes[usize::from(byte)])];
            at += 1;
            if cell & ENDS != 0 {
                return (at, cell);
            }
            row = cell as usize;
        }
        (at, u32::try_from(row).unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::{Hit, Matcher};
    use tx0_testkit::{Rng, for_each_seed};

    fn naive(patterns: &[&[u8]], text: &[u8]) -> Vec<Hit> {
        let mut hits = Vec::new();
        for end in 1..=text.len() {
            for (i, pattern) in patterns.iter().enumerate() {
                if pattern.len() <= end && text[end - pattern.len()..end].eq_ignore_ascii_case(pattern) {
                    hits.push(Hit { pattern: u32::try_from(i).unwrap(), end });
                }
            }
        }
        hits
    }

    #[test]
    fn finds_overlapping_patterns_without_regard_to_case() {
        let patterns: &[&[u8]] = &[b"he", b"she", b"his", b"hers", b"key"];
        let matcher = Matcher::new(patterns);
        let mut hits = Vec::new();
        matcher.find(b"uSHErs KEY", |hit| hits.push(hit));
        assert_eq!(hits, naive(patterns, b"uSHErs KEY"));
        assert_eq!(hits.len(), 4);
        assert_eq!(hits[0].start(&matcher), 2);
    }

    #[test]
    fn long_texts_are_walked_in_parts_that_miss_and_repeat_nothing() {
        for_each_seed(60, |seed| {
            let mut rng = Rng::new(seed);
            let alphabet = b"abcAB_-";
            let word = |rng: &mut Rng, max: usize| -> Vec<u8> {
                (0..=rng.index(max)).map(|_| *rng.pick(alphabet)).collect()
            };
            let owned: Vec<Vec<u8>> = (0..=rng.index(8)).map(|_| word(&mut rng, 6)).collect();
            let patterns: Vec<&[u8]> = owned.iter().map(Vec::as_slice).collect();
            let text = word(&mut rng, 5000);
            let from = rng.index(text.len() / 4 + 1);
            let matcher = Matcher::new(&patterns);
            let mut hits = Vec::new();
            matcher.find_from(&text, from, |hit| hits.push(hit));
            hits.sort_by_key(|h| (h.end, h.pattern));
            let mut expected = naive(&patterns, &text[from..]);
            for hit in &mut expected {
                hit.end += from;
            }
            assert_eq!(hits, expected);
        });
    }

    #[test]
    fn agrees_with_a_naive_search() {
        for_each_seed(300, |seed| {
            let mut rng = Rng::new(seed);
            let alphabet = b"abcAB_-";
            let word = |rng: &mut Rng, max: usize| -> Vec<u8> {
                (0..=rng.index(max)).map(|_| *rng.pick(alphabet)).collect()
            };
            let owned: Vec<Vec<u8>> = (0..=rng.index(8)).map(|_| word(&mut rng, 4)).collect();
            let patterns: Vec<&[u8]> = owned.iter().map(Vec::as_slice).collect();
            let text = word(&mut rng, 200);
            let matcher = Matcher::new(&patterns);
            let mut hits = Vec::new();
            matcher.find(&text, |hit| hits.push(hit));
            let mut expected = naive(&patterns, &text);
            // Duplicate patterns are reported once per index, as the naive search does.
            expected.sort_by_key(|h| (h.end, h.pattern));
            hits.sort_by_key(|h| (h.end, h.pattern));
            assert_eq!(hits, expected);
        });
    }
}
