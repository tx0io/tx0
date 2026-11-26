//! Shrinking of failing choice streams.
//!
//! One stream is simpler than another if it is shorter, or equally long and smaller at the
//! first position where they differ. Each pass proposes simpler variants of the current
//! stream, and a variant whose replay still fails replaces it. The replay reports the
//! choices it actually read, which may be fewer than proposed. Every replacement is
//! strictly simpler, so shrinking ends even without the budget.

use std::collections::HashSet;

/// Block sizes for the passes that remove or zero runs of choices. Compound values usually
/// span several choices, and removing a whole value at once keeps the rest aligned.
const BLOCKS: [usize; 4] = [8, 4, 2, 1];

/// Shrinks `choices`, for which `fails` returns the choices read by a failing replay or
/// `None` if the replay passed. Stops after `budget` replays. Returns the simplest failing
/// stream found and the number of replays spent.
pub(crate) fn shrink(
    choices: Vec<u64>,
    budget: u64,
    fails: impl FnMut(&[u64]) -> Option<Vec<u64>>,
) -> (Vec<u64>, u64) {
    let mut shrinker = Shrinker { best: choices, fails, runs: 0, budget, tried: HashSet::new() };
    loop {
        let before = shrinker.best.clone();
        for size in BLOCKS {
            shrinker.delete_blocks(size);
        }
        for size in BLOCKS {
            shrinker.zero_blocks(size);
        }
        shrinker.lower_values();
        for size in [1, 2, 4] {
            shrinker.swap_blocks(size);
        }
        shrinker.sort_windows(8);
        if shrinker.best == before || shrinker.runs >= shrinker.budget {
            return (shrinker.best, shrinker.runs);
        }
    }
}

struct Shrinker<F> {
    best: Vec<u64>,
    fails: F,
    runs: u64,
    budget: u64,
    tried: HashSet<Vec<u64>>,
}

impl<F: FnMut(&[u64]) -> Option<Vec<u64>>> Shrinker<F> {
    /// Replays `candidate` and keeps it if it still fails. Returns whether it was kept.
    fn attempt(&mut self, mut candidate: Vec<u64>) -> bool {
        while candidate.last() == Some(&0) {
            candidate.pop();
        }
        if self.runs >= self.budget
            || !simpler(&candidate, &self.best)
            || !self.tried.insert(candidate.clone())
        {
            return false;
        }
        self.runs += 1;
        match (self.fails)(&candidate) {
            Some(read) if simpler(&read, &self.best) => {
                self.best = read;
                true
            }
            _ => false,
        }
    }

    /// Removes `size` choices at each position. When that fails, also lowers the choice
    /// before the gap, which is often the length or count the removed choices belonged to.
    fn delete_blocks(&mut self, size: usize) {
        let mut i = 0;
        while i + size <= self.best.len() {
            let mut candidate = self.best.clone();
            candidate.drain(i..i + size);
            if self.attempt(candidate.clone()) {
                continue;
            }
            if let Some(previous) = i.checked_sub(1).and_then(|p| candidate.get_mut(p))
                && *previous > 0
            {
                *previous -= 1;
                if self.attempt(candidate) {
                    continue;
                }
            }
            i += 1;
        }
    }

    fn zero_blocks(&mut self, size: usize) {
        let mut i = 0;
        while i + size <= self.best.len() {
            if self.best[i..i + size].iter().any(|&c| c != 0) {
                let mut candidate = self.best.clone();
                candidate[i..i + size].fill(0);
                self.attempt(candidate);
            }
            i += 1;
        }
    }

    /// Lowers each choice as far as it still fails, by binary search. That finds the least
    /// failing value when failure is monotonic in the choice, and some smaller one when not.
    fn lower_values(&mut self) {
        for i in 0..self.best.len() {
            let Some(&value) = self.best.get(i) else { return };
            if value == 0 || self.attempt_value(i, 0) {
                continue;
            }
            let (mut passes, mut fails) = (0, value);
            while passes + 1 < fails && self.best.get(i) == Some(&fails) {
                let mid = passes + (fails - passes) / 2;
                if self.attempt_value(i, mid) {
                    fails = mid;
                } else {
                    passes = mid;
                }
            }
        }
    }

    fn attempt_value(&mut self, i: usize, value: u64) -> bool {
        let mut candidate = self.best.clone();
        candidate[i] = value;
        self.attempt(candidate)
    }

    /// Swaps adjacent blocks of `size` choices that are out of order.
    fn swap_blocks(&mut self, size: usize) {
        let mut i = 0;
        while i + 2 * size <= self.best.len() {
            let (left, right) = (&self.best[i..i + size], &self.best[i + size..i + 2 * size]);
            if left > right {
                let mut candidate = self.best.clone();
                candidate[i..i + 2 * size].rotate_left(size);
                self.attempt(candidate);
            }
            i += 1;
        }
    }

    /// Sorts each window of `size` choices.
    fn sort_windows(&mut self, size: usize) {
        let mut i = 0;
        while i + size <= self.best.len() {
            let mut candidate = self.best.clone();
            candidate[i..i + size].sort_unstable();
            if candidate != self.best {
                self.attempt(candidate);
            }
            i += 1;
        }
    }
}

/// Whether `a` is simpler than `b`: shorter, or as long and lexicographically smaller.
fn simpler(a: &[u64], b: &[u64]) -> bool {
    (a.len(), a) < (b.len(), b)
}
