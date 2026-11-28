//! Sorted index files over sealed segments, looked up in place through a memory map.
//!
//! A run lists the records of one or more sealed segments, sorted by name, with a fan-out
//! table that narrows a lookup to a few entries before a binary search. Opening a run maps
//! the file and checks its framing; nothing is read into memory, so opening a store costs the
//! same whatever it holds. Runs are merged when segments are sealed, so a store has a number
//! of runs that grows with the logarithm of its size.
//!
//! ```text
//! "TX0Y"  format: u32  segments: u32  bits: u32  count: u64
//! segments * (id: u64  length: u64  records: u32  zero: u32)       ascending ids
//! count * (name: [u8; 32]  segment: u32  ordinal: u32  offset: u32  length: u32)
//! (bits > 0) 2^bits * end: u64       number of entries whose name starts with this prefix or less
//! checksum: [u8; 32]
//! ```
//!
//! Entries are sorted by name and, for equal names, by segment from newest to oldest. The
//! segment of an entry is its position in the segment table. The fan-out table follows the
//! entries so that a merge can write a run in one pass. Lookups trust the framing only: every
//! record they lead to is verified when it is read, so a damaged entry is a miss, never wrong
//! bytes. The checksum is verified when runs are merged, which rebuilds damaged runs from
//! their segments.

use std::cmp::Ordering;
use std::fs::File;
use std::io::{self, Write};

use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_sys::Map;

const MAGIC: &[u8; 4] = b"TX0Y";
const FORMAT: u32 = 2;
const DOMAIN: &str = "tx0 segment run v2";
const HEADER: usize = 24;
const ROW: usize = 24;
pub(crate) const ENTRY: usize = 48;
const CHECKSUM: usize = 32;
/// Fan-out tables stop growing here: 2^20 buckets of 8 bytes, for runs of 16 million entries
/// and more.
const MAX_BITS: u32 = 20;

/// A sealed segment as a run describes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) id: u64,
    /// End of the last record.
    pub(crate) len: u64,
    pub(crate) records: u32,
}

/// A record as listed in a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub(crate) name: Fingerprint,
    pub(crate) segment: u64,
    pub(crate) ordinal: u32,
    pub(crate) offset: u64,
    pub(crate) len: u64,
}

/// The order of entries in a run: by name, then newest segment first.
pub(crate) fn order(a: &Listed, b: &Listed) -> Ordering {
    a.name.cmp(&b.name).then(b.segment.cmp(&a.segment))
}

/// Fan-out bits for a run of `count` entries: buckets of 16 to 32 entries.
fn bits_for(count: u64) -> u32 {
    if count < 64 { 0 } else { (count.ilog2() - 4).min(MAX_BITS) }
}

fn bucket(name: &[u8], bits: u32) -> usize {
    if bits == 0 {
        return 0;
    }
    let prefix = u32::from_be_bytes([name[0], name[1], name[2], name[3]]);
    (prefix >> (32 - bits)) as usize
}

/// Writes a run in one pass. The number of entries must be known up front.
pub(crate) struct RunWriter<W: Write> {
    out: W,
    hasher: StableHasher,
    rows: Vec<Row>,
    bits: u32,
    count: u64,
    written: u64,
    fanout: Vec<u64>,
    last: Option<Listed>,
}

impl<W: Write> RunWriter<W> {
    /// Starts a run of `count` entries over `rows`, which must be ascending by id.
    pub(crate) fn new(out: W, rows: Vec<Row>, count: u64) -> io::Result<Self> {
        let bits = bits_for(count);
        let mut writer = Self {
            out,
            hasher: StableHasher::new(DOMAIN),
            fanout: vec![0; if bits == 0 { 0 } else { 1 << bits }],
            rows,
            bits,
            count,
            written: 0,
            last: None,
        };
        let mut head = Vec::with_capacity(HEADER + writer.rows.len() * ROW);
        head.extend_from_slice(MAGIC);
        head.extend_from_slice(&FORMAT.to_le_bytes());
        let segments = u32::try_from(writer.rows.len()).map_err(|_| io::Error::other("too many segments"))?;
        head.extend_from_slice(&segments.to_le_bytes());
        head.extend_from_slice(&bits.to_le_bytes());
        head.extend_from_slice(&count.to_le_bytes());
        for row in &writer.rows {
            head.extend_from_slice(&row.id.to_le_bytes());
            head.extend_from_slice(&row.len.to_le_bytes());
            head.extend_from_slice(&row.records.to_le_bytes());
            head.extend_from_slice(&0u32.to_le_bytes());
        }
        writer.put(&head)?;
        Ok(writer)
    }

    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.hasher.write_raw(bytes);
        self.out.write_all(bytes)
    }

    /// Adds the next entry, which must not come before the previous one and must name a
    /// segment of the table.
    pub(crate) fn push(&mut self, entry: &Listed) -> io::Result<()> {
        debug_assert!(self.last.is_none_or(|last| order(&last, entry) != Ordering::Greater));
        debug_assert!(self.written < self.count);
        let segment = self
            .rows
            .binary_search_by_key(&entry.segment, |row| row.id)
            .map_err(|_| io::Error::other("an entry names a segment the run does not list"))?;
        let (Ok(offset), Ok(len)) = (u32::try_from(entry.offset), u32::try_from(entry.len)) else {
            return Err(io::Error::other("a record too large for a run"));
        };
        let mut bytes = [0; ENTRY];
        bytes[..32].copy_from_slice(entry.name.as_bytes());
        bytes[32..36].copy_from_slice(&u32::try_from(segment).unwrap_or(u32::MAX).to_le_bytes());
        bytes[36..40].copy_from_slice(&entry.ordinal.to_le_bytes());
        bytes[40..44].copy_from_slice(&offset.to_le_bytes());
        bytes[44..48].copy_from_slice(&len.to_le_bytes());
        self.put(&bytes)?;
        if self.bits > 0 {
            self.fanout[bucket(entry.name.as_bytes(), self.bits)] += 1;
        }
        self.written += 1;
        self.last = Some(*entry);
        Ok(())
    }

    /// Writes the fan-out table and the checksum, and gives back the output.
    pub(crate) fn finish(mut self) -> io::Result<W> {
        if self.written != self.count {
            return Err(io::Error::other("a run got fewer entries than announced"));
        }
        let mut total = 0;
        let mut table = Vec::with_capacity(self.fanout.len() * 8);
        for n in &self.fanout {
            total += n;
            table.extend_from_slice(&total.to_le_bytes());
        }
        self.put(&table)?;
        let checksum = self.hasher.finish();
        self.out.write_all(checksum.as_bytes())?;
        Ok(self.out)
    }
}

/// Encodes a run in memory. `rows` must be ascending by id; `entries` may come in any order
/// and must name segments that `rows` lists.
pub(crate) fn encode(rows: &[Row], entries: &mut [Listed]) -> Vec<u8> {
    entries.sort_unstable_by(order);
    let mut writer =
        RunWriter::new(Vec::new(), rows.to_vec(), entries.len() as u64).expect("writing to memory");
    for entry in entries.iter() {
        writer.push(entry).expect("entries name listed segments and fit");
    }
    writer.finish().expect("writing to memory")
}

/// An opened run.
pub(crate) struct Run {
    bytes: Bytes,
    pub(crate) rows: Vec<Row>,
    bits: u32,
    count: usize,
    entries_at: usize,
    fanout_at: usize,
}

/// The bytes of a run: mapped from its file, or owned.
enum Bytes {
    Mapped(Map),
    #[cfg_attr(not(test), allow(dead_code))]
    Owned(Vec<u8>),
}

impl std::ops::Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Self::Mapped(map) => map,
            Self::Owned(bytes) => bytes,
        }
    }
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"))
}

impl Run {
    /// Maps a run file and checks its framing. `None` if it is not a run.
    pub(crate) fn open(file: &File) -> io::Result<Option<Self>> {
        Ok(Self::parse(Bytes::Mapped(Map::of(file)?)))
    }

    #[cfg(test)]
    pub(crate) fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        Self::parse(Bytes::Owned(bytes))
    }

    fn parse(bytes: Bytes) -> Option<Self> {
        if bytes.len() < HEADER + CHECKSUM || &bytes[..4] != MAGIC || u32_at(&bytes, 4) != FORMAT {
            return None;
        }
        let segments = u32_at(&bytes, 8) as usize;
        let bits = u32_at(&bytes, 12);
        let count = usize::try_from(u64_at(&bytes, 16)).ok()?;
        if bits != bits_for(count as u64) {
            return None;
        }
        let fanout = if bits == 0 { 0 } else { 1usize << bits };
        let entries_at = HEADER.checked_add(segments.checked_mul(ROW)?)?;
        let fanout_at = entries_at.checked_add(count.checked_mul(ENTRY)?)?;
        let end = fanout_at.checked_add(fanout * 8)?.checked_add(CHECKSUM)?;
        if end != bytes.len() {
            return None;
        }
        let mut rows = Vec::with_capacity(segments);
        for i in 0..segments {
            let at = HEADER + i * ROW;
            let row =
                Row { id: u64_at(&bytes, at), len: u64_at(&bytes, at + 8), records: u32_at(&bytes, at + 16) };
            if rows.last().is_some_and(|last: &Row| last.id >= row.id) {
                return None;
            }
            rows.push(row);
        }
        if fanout > 0 && u64_at(&bytes, fanout_at + (fanout - 1) * 8) != count as u64 {
            return None;
        }
        Some(Self { bytes, rows, bits, count, entries_at, fanout_at })
    }

    pub(crate) fn len(&self) -> usize {
        self.count
    }

    /// Bytes of the file.
    pub(crate) fn file_len(&self) -> u64 {
        self.bytes.len() as u64
    }

    /// Whether the checksum matches. Reads the whole file.
    pub(crate) fn verify(&self) -> bool {
        let (body, checksum) = self.bytes.split_at(self.bytes.len() - CHECKSUM);
        Fingerprint::of_bytes(DOMAIN, body).as_bytes() == checksum
    }

    fn name_at(&self, i: usize) -> &[u8] {
        let at = self.entries_at + i * ENTRY;
        &self.bytes[at..at + 32]
    }

    /// Entry `i`, or `None` if it names no segment of the table.
    pub(crate) fn entry(&self, i: usize) -> Option<Listed> {
        let at = self.entries_at + i * ENTRY;
        let b = &self.bytes;
        let name = Fingerprint::from_bytes(b[at..at + 32].try_into().ok()?);
        let row = self.rows.get(u32_at(b, at + 32) as usize)?;
        Some(Listed {
            name,
            segment: row.id,
            ordinal: u32_at(b, at + 36),
            offset: u64::from(u32_at(b, at + 40)),
            len: u64::from(u32_at(b, at + 44)),
        })
    }

    /// The entries named `name`, newest segment first.
    pub(crate) fn find<'a>(&'a self, name: &Fingerprint) -> impl Iterator<Item = Listed> + 'a {
        let key = *name.as_bytes();
        let (mut lo, mut hi) = if self.bits == 0 {
            (0, self.count)
        } else {
            let b = bucket(&key, self.bits);
            let end =
                |b: usize| usize::try_from(u64_at(&self.bytes, self.fanout_at + b * 8)).unwrap_or(usize::MAX);
            let start = if b == 0 { 0 } else { end(b - 1) };
            (start.min(self.count), end(b).min(self.count))
        };
        // Lower bound. A damaged table at worst gives a wrong range, which is a miss.
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.name_at(mid) < &key[..] {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        (lo..self.count).map_while(move |i| if self.name_at(i) == &key[..] { self.entry(i) } else { None })
    }

    /// All entries in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = Listed> + '_ {
        (0..self.count).filter_map(|i| self.entry(i))
    }

    /// Ids of the segments the run lists.
    pub(crate) fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.rows.iter().map(|row| row.id)
    }

    /// Lets the system drop the pages of this run from the process.
    pub(crate) fn release(&self) {
        if let Bytes::Mapped(map) = &self.bytes {
            map.release();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(i: u32) -> Fingerprint {
        Fingerprint::of_bytes("run test", &i.to_le_bytes())
    }

    #[test]
    fn lookups_find_every_entry_at_every_size() {
        for count in [0u32, 1, 2, 63, 64, 65, 1000, 5000] {
            let rows = [Row { id: 3, len: 100, records: count }, Row { id: 9, len: 50, records: 1 }];
            let mut entries: Vec<Listed> = (0..count)
                .map(|i| Listed { name: name(i), segment: 3, ordinal: i, offset: u64::from(i) * 7, len: 5 })
                .collect();
            // One name twice, in two segments.
            if count > 0 {
                entries.push(Listed { name: name(0), segment: 9, ordinal: 0, offset: 16, len: 1 });
            }
            let run = Run::from_bytes(encode(&rows, &mut entries)).unwrap();
            assert!(run.verify());
            assert_eq!(run.len(), entries.len());
            assert_eq!(run.iter().count(), entries.len());
            for i in 0..count {
                let found: Vec<_> = run.find(&name(i)).collect();
                let expected = if i == 0 { 2 } else { 1 };
                assert_eq!(found.len(), expected, "count {count}, entry {i}");
                assert_eq!(found.last().unwrap().ordinal, i);
                assert_eq!(found.last().unwrap().offset, u64::from(i) * 7);
                if i == 0 {
                    assert_eq!(found[0].segment, 9, "the newest copy comes first");
                }
            }
            assert_eq!(run.find(&name(count + 1)).count(), 0);
        }
    }

    #[test]
    fn framing_damage_is_rejected() {
        let rows = [Row { id: 1, len: 10, records: 100 }];
        let mut entries: Vec<Listed> =
            (0..100).map(|i| Listed { name: name(i), segment: 1, ordinal: i, offset: 16, len: 1 }).collect();
        let bytes = encode(&rows, &mut entries);
        for cut in 0..bytes.len() {
            assert!(Run::from_bytes(bytes[..cut].to_vec()).is_none(), "cut at {cut}");
        }
        for at in 0..bytes.len() {
            let mut damaged = bytes.clone();
            damaged[at] ^= 1;
            assert!(Run::from_bytes(damaged).is_none_or(|run| !run.verify()), "byte {at}");
        }
    }
}
