//! Finding many literal strings in one pass over a text.
//!
//! The matcher is an Aho-Corasick automaton compiled into a table: one row per state and one
//! column per class of bytes, where bytes that occur in no pattern share a single class. A
//! search looks up one cell per byte of the text and reports every pattern that ends at a
//! byte, overlapping ones included. Patterns and text are compared without regard to ASCII
//! case; callers check the case of what they need to.
//!
//! Each lookup needs the state the one before it found, so a single walk over a text waits
//! for memory at every byte. A longer text is cut into a few parts that are walked side by
//! side, each from a little before its start so that it reaches its first byte in the state
//! a single walk would have; the processor overlaps their lookups.

use std::collections::VecDeque;

/// A compiled set of patterns.
#[derive(Debug)]
pub(crate) struct Matcher {
    /// The class of each byte, with uppercase ASCII folded onto lowercase.
    classes: [u8; 256],
    /// Number of classes, the width of a row of `next`.
    width: usize,
    /// `next[state * width + class]` is the state after reading a byte of `class`, stored
    /// as the start of its row, `state * width`, so that a step needs no multiplication;
    /// [`OUTPUT`] is set when patterns end in that state, so that a step that ends none
    /// looks at nothing else.
    next: Vec<u32>,
    /// `outputs[out_start[s]..out_start[s + 1]]` are the patterns that end in state `s`.
    out_start: Vec<u32>,
    outputs: Vec<u32>,
    /// The length of each pattern.
    lengths: Vec<u32>,
    /// The length of the longest pattern, the most bytes a state remembers.
    longest: usize,
}

/// The bit of a transition that says patterns end in the state it leads to.
const OUTPUT: u32 = 1 << 31;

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
        assert!(states * width < OUTPUT as usize, "the rows fit below the output bit");
        let next = next
            .iter()
            .map(|&state| {
                let state = state as usize;
                let row = u32::try_from(state * width).expect("rows fit in 32 bits");
                if out_start[state + 1] > out_start[state] { row | OUTPUT } else { row }
            })
            .collect();
        Self { classes, width, next, out_start, outputs, lengths, longest }
    }

    /// Calls `found` for every occurrence of every pattern in `text`. The hits of each
    /// part of the text come in the order of their ends and, for equal ends, of the
    /// patterns; the parts are interleaved.
    pub(crate) fn find(&self, text: &[u8], mut found: impl FnMut(Hit)) {
        if text.len() < SHORT.max(self.longest * PARTS) {
            self.walk(text, 0..text.len(), 0, 0, &mut found);
            return;
        }
        // Part `k` reports the hits that end after `bounds[k]` and up to `bounds[k + 1]`. It
        // starts reading `longest` bytes earlier: a state stands for at most that many of
        // the last bytes read, so by `bounds[k]` it is the state of a walk from the start.
        let size = text.len() / PARTS;
        let bounds: [usize; PARTS + 1] =
            std::array::from_fn(|k| if k == PARTS { text.len() } else { k * size });
        let starts: [usize; PARTS] = std::array::from_fn(|k| bounds[k].saturating_sub(self.longest));
        let together = (0..PARTS).map(|k| bounds[k + 1] - starts[k]).min().unwrap_or(0);
        let mut rows = [0usize; PARTS];
        for step in 0..together {
            for k in 0..PARTS {
                let i = starts[k] + step;
                let next = self.next[rows[k] + usize::from(self.classes[usize::from(text[i])])];
                rows[k] = (next & !OUTPUT) as usize;
                if next & OUTPUT != 0 && i >= bounds[k] {
                    self.report(rows[k], i, &mut found);
                }
            }
        }
        for k in 0..PARTS {
            self.walk(text, starts[k] + together..bounds[k + 1], rows[k], bounds[k], &mut found);
        }
    }

    /// Walks `range` of `text` from the state at `row`, reporting the hits that end at or
    /// after `report_from`.
    fn walk(
        &self,
        text: &[u8],
        range: std::ops::Range<usize>,
        mut row: usize,
        report_from: usize,
        found: &mut impl FnMut(Hit),
    ) {
        let first = range.start;
        for (i, &byte) in text[range].iter().enumerate() {
            let next = self.next[row + usize::from(self.classes[usize::from(byte)])];
            row = (next & !OUTPUT) as usize;
            if next & OUTPUT != 0 && first + i >= report_from {
                self.report(row, first + i, found);
            }
        }
    }

    /// Reports the patterns that end in the state at `row`, at byte `i`.
    fn report(&self, row: usize, i: usize, found: &mut impl FnMut(Hit)) {
        let state = row / self.width;
        let (start, end) = (self.out_start[state] as usize, self.out_start[state + 1] as usize);
        for &pattern in &self.outputs[start..end] {
            found(Hit { pattern, end: i + 1 });
        }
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
            let matcher = Matcher::new(&patterns);
            let mut hits = Vec::new();
            matcher.find(&text, |hit| hits.push(hit));
            hits.sort_by_key(|h| (h.end, h.pattern));
            assert_eq!(hits, naive(&patterns, &text));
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
