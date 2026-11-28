//! Sorted tables that are read in place.
//!
//! A table maps byte keys to byte values. It is written once, sorted by key, and read
//! straight from its bytes, typically a memory map: opening one reads its header and
//! nothing else, and a lookup is a binary search that touches a few pages. Summary
//! segments, the reverse call index and model packs are tables.
//!
//! Layout, all numbers little-endian `u32`:
//!
//! ```text
//! "tx0T" version count
//! count × (key offset, key length, value offset, value length)   offsets into the data
//! data
//! ```
//!
//! Keys are unique and sorted bytewise. A reader trusts nothing: an entry that points
//! outside the bytes reads as missing, never as a panic or as other bytes.

use std::fmt;

const MAGIC: &[u8; 4] = b"tx0T";
const VERSION: u32 = 1;
const HEADER: usize = 12;
const ENTRY: usize = 16;

/// Collects entries and writes a table.
#[derive(Debug, Default)]
pub struct TableBuilder {
    entries: Vec<(Vec<u8>, Vec<u8>)>,
}

impl TableBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an entry. Of entries with equal keys, the last one added is kept.
    pub fn insert(&mut self, key: impl Into<Vec<u8>>, value: impl Into<Vec<u8>>) {
        self.entries.push((key.into(), value.into()));
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The bytes of the table. Equal entries give equal bytes, whatever order they were
    /// added in.
    ///
    /// # Panics
    ///
    /// If the table would be larger than 4 GiB.
    #[must_use]
    pub fn finish(mut self) -> Vec<u8> {
        // Stable, so that among equal keys the last added comes last.
        self.entries.sort_by(|a, b| a.0.cmp(&b.0));
        let mut kept: Vec<(Vec<u8>, Vec<u8>)> = Vec::with_capacity(self.entries.len());
        for entry in self.entries {
            match kept.last_mut() {
                Some(last) if last.0 == entry.0 => *last = entry,
                _ => kept.push(entry),
            }
        }
        let n = |x: usize| u32::try_from(x).expect("a table is smaller than 4 GiB").to_le_bytes();
        let data_len: usize = kept.iter().map(|(k, v)| k.len() + v.len()).sum();
        let mut out = Vec::with_capacity(HEADER + kept.len() * ENTRY + data_len);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&n(kept.len()));
        let mut at = 0usize;
        for (k, v) in &kept {
            out.extend_from_slice(&n(at));
            out.extend_from_slice(&n(k.len()));
            out.extend_from_slice(&n(at + k.len()));
            out.extend_from_slice(&n(v.len()));
            at += k.len() + v.len();
        }
        for (k, v) in &kept {
            out.extend_from_slice(k);
            out.extend_from_slice(v);
        }
        out
    }
}

/// Why bytes are not a table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TableError {
    Magic,
    Version(u32),
    Truncated,
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Magic => f.write_str("not a table"),
            Self::Version(v) => write!(f, "table version {v} is not supported"),
            Self::Truncated => f.write_str("the table ends early"),
        }
    }
}

impl std::error::Error for TableError {}

/// A table read in place from bytes it owns or borrows: a `Vec<u8>`, a `&[u8]`, a map.
#[derive(Clone)]
pub struct Table<B> {
    bytes: B,
    count: usize,
}

impl<B: AsRef<[u8]>> fmt::Debug for Table<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Table")
            .field("count", &self.count)
            .field("bytes", &self.bytes.as_ref().len())
            .finish()
    }
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    let b = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

impl<B: AsRef<[u8]>> Table<B> {
    /// Opens a table. Reads only the header.
    ///
    /// # Errors
    ///
    /// If the bytes do not start like a table of this version, or are shorter than its
    /// entry list.
    pub fn open(bytes: B) -> Result<Self, TableError> {
        let b = bytes.as_ref();
        if b.get(..4) != Some(MAGIC.as_slice()) {
            return Err(if b.len() < 4 { TableError::Truncated } else { TableError::Magic });
        }
        let version = u32_at(b, 4).ok_or(TableError::Truncated)?;
        if version != VERSION as usize {
            return Err(TableError::Version(u32::try_from(version).unwrap_or(u32::MAX)));
        }
        let count = u32_at(b, 8).ok_or(TableError::Truncated)?;
        if b.len() < HEADER + count.saturating_mul(ENTRY) {
            return Err(TableError::Truncated);
        }
        Ok(Self { bytes, count })
    }

    /// The number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.count
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The bytes the table is read from.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        self.bytes.as_ref()
    }

    /// Entry `i` in key order, or `None` if it points outside the bytes.
    #[must_use]
    pub fn entry(&self, i: usize) -> Option<(&[u8], &[u8])> {
        entry_of(self.bytes.as_ref(), self.count, i)
    }

    /// The position of the first entry whose key is not less than `key`.
    #[must_use]
    pub fn lower_bound(&self, key: &[u8]) -> usize {
        lower_bound_of(self.bytes.as_ref(), self.count, key)
    }

    /// The value of `key`.
    #[must_use]
    pub fn get(&self, key: &[u8]) -> Option<&[u8]> {
        let (k, v) = self.entry(self.lower_bound(key))?;
        (k == key).then_some(v)
    }

    /// The entries whose keys start with `prefix`, in key order.
    pub fn prefixed<'a>(&'a self, prefix: &'a [u8]) -> impl Iterator<Item = (&'a [u8], &'a [u8])> + 'a {
        (self.lower_bound(prefix)..self.count)
            .map_while(move |i| self.entry(i).filter(|(k, _)| k.starts_with(prefix)))
    }

    /// Every entry in key order; damaged entries are left out.
    pub fn iter(&self) -> impl Iterator<Item = (&[u8], &[u8])> + '_ {
        (0..self.count).filter_map(|i| self.entry(i))
    }
}

/// Lookups on a borrowed table whose results live as long as the bytes, not the table.
impl<'a> Table<&'a [u8]> {
    /// As [`Table::entry`].
    #[must_use]
    pub fn entry_ref(&self, i: usize) -> Option<(&'a [u8], &'a [u8])> {
        entry_of(self.bytes, self.count, i)
    }

    /// As [`Table::get`].
    #[must_use]
    pub fn get_ref(&self, key: &[u8]) -> Option<&'a [u8]> {
        let (k, v) = self.entry_ref(lower_bound_of(self.bytes, self.count, key))?;
        (k == key).then_some(v)
    }

    /// As [`Table::prefixed`].
    pub fn prefixed_ref<'p>(
        &self,
        prefix: &'p [u8],
    ) -> impl Iterator<Item = (&'a [u8], &'a [u8])> + use<'a, 'p> {
        let (bytes, count) = (self.bytes, self.count);
        (lower_bound_of(bytes, count, prefix)..count)
            .map_while(move |i| entry_of(bytes, count, i).filter(|(k, _)| k.starts_with(prefix)))
    }

    /// As [`Table::iter`].
    pub fn iter_ref(&self) -> impl Iterator<Item = (&'a [u8], &'a [u8])> + use<'a> {
        let (bytes, count) = (self.bytes, self.count);
        (0..count).filter_map(move |i| entry_of(bytes, count, i))
    }
}

fn entry_of(b: &[u8], count: usize, i: usize) -> Option<(&[u8], &[u8])> {
    if i >= count {
        return None;
    }
    let base = HEADER + i * ENTRY;
    let data = HEADER + count * ENTRY;
    let field = |n: usize| u32_at(b, base + 4 * n);
    let (ko, kl, vo, vl) = (field(0)?, field(1)?, field(2)?, field(3)?);
    let key = b.get(data.checked_add(ko)?..data.checked_add(ko)?.checked_add(kl)?)?;
    let value = b.get(data.checked_add(vo)?..data.checked_add(vo)?.checked_add(vl)?)?;
    Some((key, value))
}

fn lower_bound_of(b: &[u8], count: usize, key: &[u8]) -> usize {
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        // A damaged entry sorts last, so a search never loops on it.
        match entry_of(b, count, mid) {
            Some((k, _)) if k < key => lo = mid + 1,
            _ => hi = mid,
        }
    }
    lo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_found_in_any_insertion_order() {
        let mut a = TableBuilder::new();
        let mut b = TableBuilder::new();
        let keys: Vec<String> = (0..200).map(|i| format!("k{}", (i * 7919) % 1000)).collect();
        for k in &keys {
            a.insert(k.as_bytes(), k.to_uppercase());
        }
        for k in keys.iter().rev() {
            b.insert(k.as_bytes(), k.to_uppercase());
        }
        let (a, b) = (a.finish(), b.finish());
        assert_eq!(a, b);
        let t = Table::open(a.as_slice()).unwrap();
        assert_eq!(t.len(), 200);
        for k in &keys {
            assert_eq!(t.get(k.as_bytes()), Some(k.to_uppercase().as_bytes()));
        }
        assert_eq!(t.get(b"k1001"), None);
        assert_eq!(t.get(b""), None);
        let sorted: Vec<&[u8]> = t.iter().map(|(k, _)| k).collect();
        assert!(sorted.windows(2).all(|w| w[0] < w[1]));
        assert!(t.prefixed(b"k99").all(|(k, _)| k.starts_with(b"k99")));
        assert_eq!(t.prefixed(b"k99").count(), keys.iter().filter(|k| k.starts_with("k99")).count());
    }

    #[test]
    fn the_last_of_equal_keys_wins() {
        let mut b = TableBuilder::new();
        b.insert("a", "1");
        b.insert("a", "2");
        let bytes = b.finish();
        let t = Table::open(bytes).unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(t.get(b"a"), Some(b"2".as_slice()));
    }

    #[test]
    fn damaged_bytes_never_panic() {
        let mut b = TableBuilder::new();
        for i in 0..50u32 {
            b.insert(i.to_be_bytes(), vec![1; i as usize]);
        }
        let good = b.finish();
        assert_eq!(Table::open(&good[..3]).unwrap_err(), TableError::Truncated);
        assert_eq!(Table::open(&b"nope0000000000"[..]).unwrap_err(), TableError::Magic);
        for cut in [20, 100, good.len() / 2, good.len() - 1] {
            if let Ok(t) = Table::open(&good[..cut]) {
                for i in 0..50u32 {
                    let _ = t.get(&i.to_be_bytes());
                }
                let _ = t.iter().count();
            }
        }
        let mut flipped = good.clone();
        for i in (12..flipped.len()).step_by(7) {
            flipped[i] ^= 0xa5;
        }
        let t = Table::open(flipped.as_slice()).unwrap();
        for i in 0..50u32 {
            let _ = t.get(&i.to_be_bytes());
        }
    }
}
