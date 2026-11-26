//! Generators that draw from a recorded stream of choices.

use std::fmt::Debug;
use std::ops::RangeInclusive;
use std::panic;

use crate::Rng;

/// Choices after this many read as zero, so every generator built from the combinators
/// below terminates.
const MAX_CHOICES: usize = 1 << 16;

/// Depth at which [`Gen::branch`] stops choosing compound values.
const MAX_DEPTH: u64 = 6;

/// Expected number of elements [`Gen::vec`] adds beyond the minimum, when the range allows.
const EXTRA_ELEMENTS: u64 = 6;

/// The source that generators draw from.
///
/// Every value is derived from choices: integers in ranges that the generator asks for.
/// Choices come from a seeded [`Rng`] or from a recorded stream, and every choice read is
/// kept, so the stream replays the case exactly. A stream that ends early reads as zeros.
///
/// All combinators map smaller choices to simpler values and the choice zero to the
/// simplest one: the integer nearest to zero, `false`, the shortest vector, a leaf. This is
/// what lets [`check`](crate::check) shrink any generator by shrinking its stream, without
/// knowing what the values are.
#[derive(Debug)]
pub struct Gen {
    choices: Vec<u64>,
    cursor: usize,
    rng: Option<Rng>,
    depth: u64,
    shown: Option<Vec<String>>,
}

/// Panic payload with which [`Gen::reject`] discards a case.
pub(crate) struct Rejected;

impl Gen {
    /// A generator whose choices come from `Rng::new(seed)`.
    #[must_use]
    pub fn from_seed(seed: u64) -> Self {
        Self { choices: Vec::new(), cursor: 0, rng: Some(Rng::new(seed)), depth: 0, shown: None }
    }

    /// A generator that reads `choices`, then zeros.
    #[must_use]
    pub fn replay(choices: &[u64]) -> Self {
        Self { choices: choices.to_vec(), cursor: 0, rng: None, depth: 0, shown: None }
    }

    /// Records the `Debug` output of every value passed through [`Gen::draw`].
    pub(crate) fn showing(mut self) -> Self {
        self.shown = Some(Vec::new());
        self
    }

    pub(crate) fn take_shown(&mut self) -> Vec<String> {
        self.shown.take().unwrap_or_default()
    }

    /// The choices read so far. A recorded choice that was larger than its range allowed
    /// appears reduced into the range.
    #[must_use]
    pub fn choices(&self) -> &[u64] {
        &self.choices[..self.cursor]
    }

    /// The choices read, without trailing zeros, which replay the same way.
    pub(crate) fn into_choices(mut self) -> Vec<u64> {
        self.choices.truncate(self.cursor);
        while self.choices.last() == Some(&0) {
            self.choices.pop();
        }
        self.choices
    }

    /// The next choice, in `0..=max`. A choice with only one possible value is not read.
    fn choice(&mut self, max: u64) -> u64 {
        if max == 0 || self.cursor >= MAX_CHOICES {
            return 0;
        }
        let value = if let Some(recorded) = self.choices.get_mut(self.cursor) {
            if let Some(n) = max.checked_add(1) {
                *recorded %= n;
            }
            *recorded
        } else if let Some(rng) = &mut self.rng {
            let value = match max.checked_add(1) {
                Some(n) => rng.below(n),
                None => rng.next_u64(),
            };
            self.choices.push(value);
            value
        } else {
            return 0;
        };
        self.cursor += 1;
        value
    }

    /// Uniform in `0..n`.
    ///
    /// # Panics
    ///
    /// If `n` is zero.
    #[track_caller]
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "empty range");
        self.choice(n - 1)
    }

    /// Uniform index into a collection of length `len`.
    ///
    /// # Panics
    ///
    /// If `len` is zero.
    #[track_caller]
    pub fn index(&mut self, len: usize) -> usize {
        usize::try_from(self.below(len as u64)).expect("index fits")
    }

    /// One of `items`, uniformly. Shrinks towards the first.
    ///
    /// # Panics
    ///
    /// If `items` is empty.
    #[track_caller]
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.index(items.len())]
    }

    /// True with probability `num / den`. Shrinks towards false.
    ///
    /// # Panics
    ///
    /// Unless `num <= den` and `den > 0`.
    #[track_caller]
    pub fn ratio(&mut self, num: u64, den: u64) -> bool {
        assert!(num <= den && den > 0, "invalid ratio {num}/{den}");
        self.choice(den - 1) >= den - num
    }

    pub fn bool(&mut self) -> bool {
        self.ratio(1, 2)
    }

    /// Any value of an integer type. See [`Gen::int_in`] for the distribution.
    pub fn int<T: Int>(&mut self) -> T {
        self.int_in(T::MIN..=T::MAX)
    }

    /// An integer in `range`. Small distances from zero (or from the bound nearest to it)
    /// are as likely as large ones: the number of significant bits is chosen first, then
    /// the value. Shrinks towards zero, and towards positive values.
    ///
    /// # Panics
    ///
    /// If `range` is empty.
    #[track_caller]
    pub fn int_in<T: Int>(&mut self, range: RangeInclusive<T>) -> T {
        let (lo, hi) = (range.start().to_i128(), range.end().to_i128());
        assert!(lo <= hi, "empty range");
        let origin = 0.clamp(lo, hi);
        let (above, below) = (hi - origin, origin - lo);
        let value = if below == 0 || (above > 0 && !self.bool()) {
            origin + self.magnitude(above)
        } else if above == 0 {
            origin - self.magnitude(below)
        } else {
            origin - 1 - self.magnitude(below - 1)
        };
        T::from_i128(value)
    }

    /// A value in `0..=max`, with a uniformly chosen bit width.
    fn magnitude(&mut self, max: i128) -> i128 {
        let max = u64::try_from(max).expect("integer ranges span at most 64 bits");
        let width = self.choice(u64::from(u64::BITS - max.leading_zeros()));
        let cap = if width == 0 { 0 } else { u64::MAX >> (64 - width) };
        i128::from(self.choice(cap.min(max)))
    }

    /// A vector with a length in `len`, of elements made by `item`. Beyond the minimum,
    /// each further element is preceded by a choice to continue, so shrinking can remove
    /// any element by deleting its choices.
    ///
    /// # Panics
    ///
    /// If `len` is empty.
    #[track_caller]
    pub fn vec<T>(&mut self, len: RangeInclusive<usize>, mut item: impl FnMut(&mut Self) -> T) -> Vec<T> {
        let (min, max) = (*len.start(), *len.end());
        assert!(min <= max, "empty range");
        let mut out = Vec::with_capacity(min);
        while out.len() < min {
            out.push(item(self));
        }
        let extra = ((max - min) as u64).min(EXTRA_ELEMENTS);
        while out.len() < max && self.ratio(extra, extra + 1) {
            out.push(item(self));
        }
        out
    }

    /// Bytes, with a length in `len`.
    pub fn bytes(&mut self, len: RangeInclusive<usize>) -> Vec<u8> {
        self.vec(len, Self::int)
    }

    /// Any character. A quarter each are lowercase ASCII letters, ASCII, the Basic
    /// Multilingual Plane and all of Unicode. Shrinks towards `'a'`.
    pub fn char(&mut self) -> char {
        const SURROGATES: u32 = 0x800;
        let max = match self.below(4) {
            0 => return char::from(b'a' + self.int_in(0..=25u8)),
            1 => return char::from(self.int_in(0..=0x7fu8)),
            2 => 0xffff - SURROGATES,
            _ => u32::from(char::MAX) - SURROGATES,
        };
        let n = self.int_in(0..=max);
        let n = if n >= 0xd800 { n + SURROGATES } else { n };
        // Every `n` is a scalar value now, so the fallback is never taken.
        char::from_u32(n).unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    /// A string of characters made by [`Gen::char`], with a length in `len` counted in
    /// characters.
    pub fn string(&mut self, len: RangeInclusive<usize>) -> String {
        self.vec(len, Self::char).into_iter().collect()
    }

    /// A string of characters from `alphabet`, with a length in `len` counted in characters.
    ///
    /// # Panics
    ///
    /// If `alphabet` is empty and `len` allows a character.
    #[track_caller]
    pub fn string_of(&mut self, len: RangeInclusive<usize>, alphabet: &str) -> String {
        let chars: Vec<char> = alphabet.chars().collect();
        self.vec(len, |g| *g.pick(&chars)).into_iter().collect()
    }

    /// Whether a recursive generator should make a compound value here rather than a leaf.
    /// The chance falls with [`Gen::depth`] and is zero from depth 6 on, which bounds the
    /// size of recursive values. Shrinks towards a leaf.
    pub fn branch(&mut self) -> bool {
        self.depth < MAX_DEPTH && self.ratio(MAX_DEPTH - self.depth, 2 * MAX_DEPTH)
    }

    /// Runs `f` one level deeper, for the parts of a compound value.
    pub fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.depth += 1;
        let value = f(self);
        self.depth -= 1;
        value
    }

    /// Number of enclosing [`Gen::nested`] calls.
    #[must_use]
    pub fn depth(&self) -> u64 {
        self.depth
    }

    /// Runs the generator `f` and returns its value, which a failure report shows.
    pub fn draw<T: Debug>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let value = f(self);
        if let Some(shown) = &mut self.shown {
            shown.push(format!("{value:#?}"));
        }
        value
    }

    /// Discards the current case. It counts neither as a pass nor as a failure.
    pub fn reject(&mut self) -> ! {
        panic::resume_unwind(Box::new(Rejected))
    }

    /// Discards the current case unless `condition` holds.
    pub fn assume(&mut self, condition: bool) {
        if !condition {
            self.reject();
        }
    }
}

/// Integer types that [`Gen::int`] and [`Gen::int_in`] generate.
pub trait Int: Copy + sealed::Sealed {
    const MIN: Self;
    const MAX: Self;
    fn to_i128(self) -> i128;
    fn from_i128(value: i128) -> Self;
}

mod sealed {
    pub trait Sealed {}
}

macro_rules! int {
    ($($t:ty),*) => {$(
        impl sealed::Sealed for $t {}

        impl Int for $t {
            const MIN: Self = <$t>::MIN;
            const MAX: Self = <$t>::MAX;

            fn to_i128(self) -> i128 {
                i128::try_from(self).expect("64 bits at most")
            }

            fn from_i128(value: i128) -> Self {
                Self::try_from(value).expect("value in range")
            }
        }
    )*};
}

int!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);
