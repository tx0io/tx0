//! Finding duplicated code in token streams.
//!
//! A run of at least `min_tokens` equal tokens that occurs twice is a clone. Comparing every
//! pair of positions would cost the square of the code, so the search goes in two steps:
//!
//! 1. Each file is reduced to a few **fingerprints**: hashes of short runs of tokens
//!    (grams), of which only the smallest in every window of positions is kept. Two equal
//!    runs of `min_tokens` tokens contain a window with the same grams, so they share at
//!    least one kept fingerprint, at the same offset into the run. About one position in
//!    `(min_tokens - gram) / 2` is kept, which makes the fingerprints of a file small
//!    enough to cache beside its measures and to compare across a whole tree.
//! 2. Positions with equal fingerprints are compared token by token and extended in both
//!    directions as far as the tokens agree. Only the files that share fingerprints have
//!    to be loaded for this.
//!
//! Every result is checked against the tokens themselves, so the hashes only decide where
//! to look, never what is reported.

use std::collections::HashMap;

use crate::encode::{Reader, Writer};
use crate::{SEPARATOR, TokenStream};

/// How long a duplicated run must be to count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub min_tokens: u32,
    pub min_lines: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self { min_tokens: 100, min_lines: 5 }
    }
}

/// The length of the grams that are hashed, for a minimum length of runs.
fn gram(min_tokens: u32) -> u32 {
    min_tokens.min((min_tokens / 4).max(8)).max(1)
}

/// The base of the rolling hash of grams.
const BASE: u64 = 0x0100_0000_01b3;

/// The kept fingerprints of a token stream: `(hash, position)` pairs in order of position.
#[must_use]
pub fn fingerprints(tokens: &[u32], min_tokens: u32) -> Vec<(u64, u32)> {
    let g = gram(min_tokens) as usize;
    let window = (min_tokens as usize).saturating_sub(g) + 1;
    if tokens.len() < g || g == 0 {
        return Vec::new();
    }
    // Hashes of every gram, `u64::MAX` for grams that cross a separator.
    let top = (1..g).fold(1u64, |p, _| p.wrapping_mul(BASE));
    let mut hashes = Vec::with_capacity(tokens.len() - g + 1);
    let mut rolling = 0u64;
    let mut since_separator = 0usize;
    for (i, &t) in tokens.iter().enumerate() {
        if i >= g {
            rolling = rolling.wrapping_sub(u64::from(tokens[i - g]).wrapping_mul(top));
        }
        rolling = rolling.wrapping_mul(BASE).wrapping_add(u64::from(t));
        since_separator = if t == SEPARATOR { 0 } else { since_separator + 1 };
        if i + 1 >= g {
            hashes.push(if since_separator >= g { mix(rolling) } else { u64::MAX });
        }
    }
    // The rightmost smallest hash of every window, each position once.
    let mut kept = Vec::new();
    let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    let mut last = usize::MAX;
    for i in 0..hashes.len() {
        while queue.back().is_some_and(|&j| hashes[j] >= hashes[i]) {
            queue.pop_back();
        }
        queue.push_back(i);
        while queue.front().is_some_and(|&j| j + window <= i) {
            queue.pop_front();
        }
        if i + 1 >= window.min(hashes.len()) {
            let j = queue[0];
            if j != last && hashes[j] != u64::MAX {
                kept.push((hashes[j], u32::try_from(j).unwrap_or(u32::MAX)));
                last = j;
            }
        }
    }
    kept
}

/// Spreads the bits of a rolling hash, so the smallest hashes are spread over the text.
fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[must_use]
pub fn encode_fingerprints(fingerprints: &[(u64, u32)]) -> Vec<u8> {
    let mut w = Writer::default();
    w.number(fingerprints.len() as u64);
    let mut previous = 0;
    for &(hash, position) in fingerprints {
        w.bytes.extend_from_slice(&hash.to_le_bytes());
        w.number(u64::from(position - previous));
        previous = position;
    }
    w.bytes
}

#[must_use]
pub fn decode_fingerprints(bytes: &[u8]) -> Option<Vec<(u64, u32)>> {
    let mut r = Reader::new(bytes);
    let count = usize::try_from(r.number()?).ok()?;
    if count > bytes.len() / 8 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    let mut position = 0u32;
    for _ in 0..count {
        let hash = r.raw_u64()?;
        position = position.checked_add(r.small()?)?;
        out.push((hash, position));
    }
    r.is_empty().then_some(out)
}

/// Where a duplicated run is: a file by its index, and a range of tokens and lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub file: u32,
    pub start: u32,
    /// The token after the run.
    pub end: u32,
    pub first_line: u32,
    pub last_line: u32,
}

/// A run of tokens that occurs at two places. `original` is the one earlier in the order of
/// files and positions; a run that occurs more often is reported as copies of the occurrence
/// before each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Clone {
    pub copy: Place,
    pub original: Place,
    /// A hash of the tokens of the run, the same for every copy of it.
    pub hash: u64,
}

impl Clone {
    #[must_use]
    pub fn tokens(&self) -> u32 {
        self.copy.end - self.copy.start
    }
}

/// Pairs of positions that start with the same fingerprint, each paired with the position
/// before it in the order of files and positions: `(original file, position, copy file,
/// position)`. Pairing neighbours rather than every pair keeps the work linear in the
/// number of fingerprints, also for code that repeats itself many times.
#[must_use]
pub fn candidates(fingerprints: &[&[(u64, u32)]]) -> Vec<(u32, u32, u32, u32)> {
    let mut all: Vec<(u64, u32, u32)> = Vec::new();
    for (file, list) in fingerprints.iter().enumerate() {
        let file = u32::try_from(file).unwrap_or(u32::MAX);
        all.extend(list.iter().map(|&(hash, position)| (hash, file, position)));
    }
    all.sort_unstable();
    let mut out = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let mut j = i + 1;
        while j < all.len() && all[j].0 == all[i].0 {
            out.push((all[j - 1].1, all[j - 1].2, all[j].1, all[j].2));
            j += 1;
        }
        i = j;
    }
    out.sort_unstable();
    out
}

/// The clones at the candidate positions, extended as far as the tokens agree. `streams`
/// holds, by file index, the token stream of every file that occurs in a candidate.
#[must_use]
pub fn extend(
    candidates: &[(u32, u32, u32, u32)],
    streams: &[Option<TokenStream>],
    options: Options,
) -> Vec<Clone> {
    let stream = |file: u32| streams.get(file as usize).and_then(Option::as_ref);
    let g = gram(options.min_tokens);
    // The end of the ranges already found, by the pair of files and the distance between
    // the copies. Candidates come sorted by file and position, so for one key every range
    // found so far starts at or before `pa`: `pa` lies in one of them exactly when it lies
    // before the furthest end, and one number per key replaces the list of ranges.
    let mut found: HashMap<(u32, u32, i64), u32> = HashMap::new();
    let mut clones = Vec::new();
    for &(fa, pa, fb, pb) in candidates {
        let key = (fa, fb, i64::from(pb) - i64::from(pa));
        if found.get(&key).is_some_and(|&end| pa < end) {
            continue;
        }
        let (Some(sa), Some(sb)) = (stream(fa), stream(fb)) else { continue };
        let (a, b) = (&sa.hashes, &sb.hashes);
        let same = fa == fb;
        let equal = |i: usize, j: usize| a[i] == b[j] && a[i] != SEPARATOR;
        let (pa, pb) = (pa as usize, pb as usize);
        if pa + (g as usize) > a.len() || pb + (g as usize) > b.len() {
            continue;
        }
        // Forward, in a file with itself only up to where the copy starts.
        let limit = if same { pb.saturating_sub(pa) } else { usize::MAX };
        let mut forward = 0;
        while forward < limit
            && pa + forward < a.len()
            && pb + forward < b.len()
            && equal(pa + forward, pb + forward)
        {
            forward += 1;
        }
        if forward < g as usize {
            continue; // the hashes collided
        }
        let back_limit = if same { pb - pa - forward } else { usize::MAX };
        let mut back = 0;
        while back < back_limit && back < pa && back < pb && equal(pa - back - 1, pb - back - 1) {
            back += 1;
        }
        let (start_a, start_b, len) = (pa - back, pb - back, back + forward);
        let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let end = found.entry(key).or_insert(0);
        *end = (*end).max(to_u32(start_a + len));
        if len < options.min_tokens as usize {
            continue;
        }
        let place = |file: u32, s: &TokenStream, start: usize| Place {
            file,
            start: to_u32(start),
            end: to_u32(start + len),
            first_line: s.lines[start],
            last_line: s.lines[start + len - 1],
        };
        let original = place(fa, sa, start_a);
        let copy = place(fb, sb, start_b);
        let lines = |p: &Place| p.last_line - p.first_line + 1;
        if lines(&original).min(lines(&copy)) < options.min_lines {
            continue;
        }
        let hash = a[start_a..start_a + len]
            .iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, &t| (h ^ u64::from(t)).wrapping_mul(0x0100_0000_01b3));
        clones.push(Clone { copy, original, hash });
    }
    // Repetitive code also matches itself shifted, in runs that lie inside a longer run at
    // both of its places. Those say nothing new.
    clones.sort_unstable_by(|a, b| b.tokens().cmp(&a.tokens()).then_with(|| a.cmp(b)));
    // Only runs between the same two files can cover each other, so they are compared by
    // pair of files.
    let mut kept: HashMap<(u32, u32), Vec<Clone>> = HashMap::new();
    for clone in clones {
        let inside = |p: &Place, q: &Place| p.file == q.file && q.start <= p.start && p.end <= q.end;
        let pair = (clone.copy.file.min(clone.original.file), clone.copy.file.max(clone.original.file));
        let same_files = kept.entry(pair).or_default();
        let covered = same_files.iter().any(|k| {
            (inside(&clone.copy, &k.copy) || inside(&clone.copy, &k.original))
                && (inside(&clone.original, &k.original) || inside(&clone.original, &k.copy))
        });
        if !covered {
            same_files.push(clone);
        }
    }
    let mut out: Vec<Clone> = kept.into_values().flatten().collect();
    out.sort_unstable();
    out
}

/// The places of `clones` by file index, for `files` files: each clone's copy and original
/// under its own file, so that each file's lines are found from its own places rather than
/// from a scan of every clone.
#[must_use]
pub fn places_by_file(clones: &[Clone], files: usize) -> Vec<Vec<Place>> {
    let mut by_file = vec![Vec::new(); files];
    for place in clones.iter().flat_map(|c| [c.copy, c.original]) {
        if let Some(places) = by_file.get_mut(place.file as usize) {
            places.push(place);
        }
    }
    by_file
}

/// The lines of a file that are part of some clone, sorted: the lines where the tokens of
/// its copies and originals start. `places` are the places in this file, as
/// [`places_by_file`] gives them.
#[must_use]
pub fn duplicated_lines(places: &[Place], stream: &TokenStream) -> Vec<u32> {
    let mut lines = Vec::new();
    for place in places {
        lines.extend_from_slice(&stream.lines[place.start as usize..place.end as usize]);
    }
    lines.sort_unstable();
    lines.dedup();
    lines
}
