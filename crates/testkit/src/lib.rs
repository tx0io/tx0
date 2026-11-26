//! Test support: a deterministic random generator, case counts and temporary directories.
//!
//! Every generated test is driven by a seed. A failing case prints its seed, and
//! `TX0_SEED=<seed>` reruns exactly that case. `TX0_CASES=<n>` scales the number of cases,
//! so the same tests run briefly on every commit and for hours on the nightly runners.

use std::env;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

/// xoshiro256**, seeded through `SplitMix64`. The algorithm is frozen: a seed must produce
/// the same cases in every version, or recorded failures could no longer be replayed.
#[derive(Clone, Debug)]
pub struct Rng([u64; 4]);

impl Rng {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut state = seed;
        let mut next = || {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        };
        Self([next(), next(), next(), next()])
    }

    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.0;
        let result = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }

    /// Uniform in `0..n`, without modulo bias.
    ///
    /// # Panics
    ///
    /// If `n` is zero.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "empty range");
        let zone = u64::MAX - u64::MAX % n;
        loop {
            let x = self.next_u64();
            if x < zone {
                return x % n;
            }
        }
    }

    /// Uniform index into a collection of length `len`.
    ///
    /// # Panics
    ///
    /// If `len` is zero.
    pub fn index(&mut self, len: usize) -> usize {
        usize::try_from(self.below(len as u64)).expect("index fits")
    }

    /// True with probability `num / den`.
    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.index(items.len())]
    }

    pub fn fill(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(8) {
            let bytes = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }
}

/// Number of generated cases: `TX0_CASES` if set, otherwise `default`.
///
/// # Panics
///
/// If `TX0_CASES` is set but not a number.
#[must_use]
pub fn cases(default: u64) -> u64 {
    match env::var("TX0_CASES") {
        Ok(value) => value.parse().expect("TX0_CASES must be a number"),
        Err(_) => default,
    }
}

/// Runs `case` once per seed. With `TX0_SEED` set, runs only that seed. A failing seed is
/// reported before the panic continues.
///
/// # Panics
///
/// When a case panics, or when `TX0_SEED` is not a number.
pub fn for_each_seed(default_cases: u64, mut case: impl FnMut(u64)) {
    let seeds: Vec<u64> = match env::var("TX0_SEED") {
        Ok(value) => vec![value.parse().expect("TX0_SEED must be a number")],
        Err(_) => (0..cases(default_cases)).collect(),
    };
    for seed in seeds {
        if let Err(panic) = panic::catch_unwind(AssertUnwindSafe(|| case(seed))) {
            eprintln!("failing case: TX0_SEED={seed}");
            panic::resume_unwind(panic);
        }
    }
}

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

/// A fresh directory, removed when dropped.
#[derive(Debug)]
pub struct TempDir(PathBuf);

impl TempDir {
    /// # Panics
    ///
    /// If the directory cannot be created.
    #[must_use]
    pub fn new() -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("tx0-test-{}-{n}", process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temporary directory");
        Self(path)
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Default for TempDir {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
