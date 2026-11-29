//! Dense numbers for the names of one file, and the hash that the maps behind them use.
//!
//! Name resolution compares identifiers by their text again and again: a declaration
//! against the others of its scope, a use against every scope around it. Hashing the bytes
//! of an identifier once and working with a small number afterwards turns those lookups
//! into array reads. [`Names`] gives each distinct text a number in the order it is first
//! seen, so the numbers are dense and fit tables indexed by name.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A fast hash for short keys such as identifiers and small integers. It is not resistant to
/// chosen collisions, which is no concern for maps that live as long as the analysis of one
/// file and are never iterated into an output.
#[derive(Clone, Copy, Debug, Default)]
pub struct FastHasher(u64);

const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

impl FastHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(SEED);
    }
}

impl Hasher for FastHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, rest) = bytes.as_chunks::<8>();
        for chunk in chunks {
            self.add(u64::from_le_bytes(*chunk));
        }
        if !rest.is_empty() {
            let mut word = [0u8; 8];
            word[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(word) ^ ((rest.len() as u64) << 59));
        }
    }

    #[inline]
    fn write_u8(&mut self, n: u8) {
        self.add(u64::from(n));
    }

    #[inline]
    fn write_u16(&mut self, n: u16) {
        self.add(u64::from(n));
    }

    #[inline]
    fn write_u32(&mut self, n: u32) {
        self.add(u64::from(n));
    }

    #[inline]
    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }

    #[inline]
    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        // The multiplication only carries upwards, and tables take their index from the low
        // bits, so the well-mixed high bits are moved there.
        self.0.rotate_left(26)
    }
}

/// The [`std::hash::BuildHasher`] of [`FastHasher`].
pub type FastBuild = BuildHasherDefault<FastHasher>;

/// A hash map with [`FastHasher`].
pub type FastMap<K, V> = HashMap<K, V, FastBuild>;

/// A hash set with [`FastHasher`].
pub type FastSet<K> = std::collections::HashSet<K, FastBuild>;

/// The number of a name within one [`Names`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NameId(pub u32);

impl NameId {
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// The distinct names of a file, numbered from zero in the order they were first seen.
#[derive(Debug, Default)]
pub struct Names<'a> {
    ids: FastMap<&'a [u8], NameId>,
    texts: Vec<&'a [u8]>,
}

impl<'a> Names<'a> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The number of `text`, given a new one if it was not seen before.
    ///
    /// # Panics
    ///
    /// If there are 2^32 distinct names, which a tree cannot hold.
    pub fn intern(&mut self, text: &'a [u8]) -> NameId {
        let next = self.texts.len();
        let id = *self.ids.entry(text).or_insert_with(|| {
            NameId(u32::try_from(next).expect("a file has fewer than 2^32 distinct names"))
        });
        if id.index() == next {
            self.texts.push(text);
        }
        id
    }

    /// The number of `text`, if it was seen.
    #[must_use]
    pub fn get(&self, text: &[u8]) -> Option<NameId> {
        self.ids.get(text).copied()
    }

    /// The text of a name.
    #[must_use]
    pub fn text(&self, id: NameId) -> &'a [u8] {
        self.texts[id.index()]
    }

    /// How many distinct names there are; every [`NameId`] is below this.
    #[must_use]
    pub fn len(&self) -> usize {
        self.texts.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }
}

/// What each name means in each scope that declares it, for name resolution: a value, such
/// as a variable number, per scope and [`NameId`]. Each name has a short list of the scopes
/// that declare it, usually one, so a lookup that walks out through the scopes around a use
/// scans that list at each scope instead of hashing. A name that many scopes declare, such
/// as `e` in minified code, where thousands of functions take a parameter of that name, is
/// looked up in a map instead, so that no lookup costs more than a few steps.
#[derive(Debug, Default)]
pub struct ScopeTable {
    /// The latest entry of each name, by [`NameId`], or `u32::MAX`.
    heads: Vec<u32>,
    /// Scope, value and the next entry of the same name.
    entries: Vec<(u32, u32, u32)>,
    /// How many scopes declare each name, up to [`LONG_LIST`].
    counts: Vec<u8>,
    /// The values of the names that more than [`LONG_LIST`] scopes declare, by scope and name.
    common: FastMap<(u32, u32), u32>,
}

/// The longest list of scopes that is scanned rather than hashed.
const LONG_LIST: u8 = 8;

impl ScopeTable {
    /// The value of `name` in `scope`, if `scope` declares it.
    #[must_use]
    pub fn find(&self, scope: u32, name: NameId) -> Option<u32> {
        if self.counts.get(name.index()).is_some_and(|&count| count > LONG_LIST) {
            return self.common.get(&(scope, name.0)).copied();
        }
        let mut at = self.heads.get(name.index()).copied().unwrap_or(u32::MAX);
        while let Some(&(declared_in, value, next)) = self.entries.get(at as usize) {
            if declared_in == scope {
                return Some(value);
            }
            at = next;
        }
        None
    }

    /// Declares `name` in `scope` with `value`. A scope declares each name once.
    ///
    /// # Panics
    ///
    /// If there are 2^32 entries, which a tree cannot hold.
    pub fn add(&mut self, scope: u32, name: NameId, value: u32) {
        debug_assert!(self.find(scope, name).is_none(), "a scope declares each name once");
        if self.heads.len() <= name.index() {
            self.heads.resize(name.index() + 1, u32::MAX);
            self.counts.resize(name.index() + 1, 0);
        }
        let head = &mut self.heads[name.index()];
        self.entries.push((scope, value, *head));
        *head = u32::try_from(self.entries.len() - 1).expect("fewer than 2^32 declarations");
        let count = &mut self.counts[name.index()];
        match (*count).cmp(&LONG_LIST) {
            Ordering::Less => *count += 1,
            Ordering::Equal => {
                // The list has become long: from now on the name is found in the map, which
                // takes the whole list.
                *count += 1;
                let mut at = *head;
                while let Some(&(declared_in, value, next)) = self.entries.get(at as usize) {
                    self.common.insert((declared_in, name.0), value);
                    at = next;
                }
            }
            Ordering::Greater => {
                self.common.insert((scope, name.0), value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasher, Hasher};

    use super::{FastBuild, NameId, Names, ScopeTable};

    #[test]
    fn names_are_numbered_densely_in_order_of_first_sight() {
        let mut names = Names::new();
        assert_eq!(names.intern(b"alpha"), NameId(0));
        assert_eq!(names.intern(b"beta"), NameId(1));
        assert_eq!(names.intern(b"alpha"), NameId(0));
        assert_eq!(names.get(b"beta"), Some(NameId(1)));
        assert_eq!(names.get(b"gamma"), None);
        assert_eq!(names.text(NameId(1)), b"beta");
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn scope_tables_find_each_name_in_the_scopes_that_declare_it() {
        let mut table = ScopeTable::default();
        table.add(0, NameId(3), 10);
        table.add(2, NameId(3), 11);
        table.add(2, NameId(0), 12);
        assert_eq!(table.find(0, NameId(3)), Some(10));
        assert_eq!(table.find(2, NameId(3)), Some(11));
        assert_eq!(table.find(1, NameId(3)), None);
        assert_eq!(table.find(2, NameId(0)), Some(12));
        assert_eq!(table.find(0, NameId(7)), None);
    }

    #[test]
    fn names_that_many_scopes_declare_are_found_in_each_of_them() {
        let mut table = ScopeTable::default();
        for scope in 0..1000 {
            table.add(scope * 2, NameId(1), scope + 100);
            if scope % 3 == 0 {
                table.add(scope * 2, NameId(0), scope);
            }
        }
        for scope in 0..1000 {
            assert_eq!(table.find(scope * 2, NameId(1)), Some(scope + 100));
            assert_eq!(table.find(scope * 2 + 1, NameId(1)), None);
            assert_eq!(table.find(scope * 2, NameId(0)), (scope % 3 == 0).then_some(scope));
        }
    }

    #[test]
    fn texts_that_share_a_prefix_hash_apart() {
        let hash = |bytes: &[u8]| {
            let mut h = FastBuild::default().build_hasher();
            h.write(bytes);
            h.finish()
        };
        assert_ne!(hash(b"a"), hash(b"a\0"));
        assert_ne!(hash(b"abcdefgh"), hash(b"abcdefghi"));
    }
}
