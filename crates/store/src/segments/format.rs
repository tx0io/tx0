//! On-disk encodings. Integers are little-endian.
//!
//! A segment is a header followed by records, back to back:
//!
//! ```text
//! header   "TX0S"  format: u32  segment id: u64
//! record   name: [u8; 32]  length: u64  payload: [u8; length]  checksum: [u8; 16]
//! ```
//!
//! The checksum is a hash of name, length and payload. A record counts only if it is complete
//! and its checksum matches, so a scan ends at the first record that a crash tore or that was
//! damaged later, and a read never returns bytes other than those written under the name.
//!
//! A sealed segment has an index file listing its records, so that opening a store does not
//! have to read the segments themselves:
//!
//! ```text
//! "TX0X"  format: u32  segment id: u64  segment length: u64  count: u64
//! count * (name: [u8; 32]  length: u64)
//! checksum: [u8; 32]
//! ```
//!
//! A marks file records which records of sealed segments were read, one bit per record:
//!
//! ```text
//! "TX0R"  format: u32  count: u64
//! count * (segment id: u64  records: u32  words: [u64; ceil(records / 64)])
//! checksum: [u8; 32]
//! ```

use std::ops::Range;

use tx0_fingerprint::{Fingerprint, StableHasher};

const FORMAT: u32 = 1;
const SEGMENT_MAGIC: &[u8; 4] = b"TX0S";
const INDEX_MAGIC: &[u8; 4] = b"TX0X";
const MARKS_MAGIC: &[u8; 4] = b"TX0R";
const RECORD_DOMAIN: &str = "tx0 segment record v1";
const INDEX_DOMAIN: &str = "tx0 segment index v1";
const MARKS_DOMAIN: &str = "tx0 segment marks v1";

pub(crate) const SEGMENT_HEADER_LEN: usize = 16;
pub(crate) const SEGMENT_HEADER: u64 = SEGMENT_HEADER_LEN as u64;
pub(crate) const RECORD_HEADER: usize = 40;
const CHECKSUM: usize = 16;
/// Bytes a record takes besides its payload.
pub(crate) const RECORD_OVERHEAD: u64 = (RECORD_HEADER + CHECKSUM) as u64;

pub(crate) fn segment_header(id: u64) -> [u8; SEGMENT_HEADER_LEN] {
    let mut out = [0; SEGMENT_HEADER_LEN];
    out[..4].copy_from_slice(SEGMENT_MAGIC);
    out[4..8].copy_from_slice(&FORMAT.to_le_bytes());
    out[8..].copy_from_slice(&id.to_le_bytes());
    out
}

/// Computes a record checksum while the payload streams past.
pub(crate) struct RecordHasher(StableHasher);

impl RecordHasher {
    pub(crate) fn new(name: Fingerprint, len: u64) -> Self {
        let mut hasher = StableHasher::new(RECORD_DOMAIN);
        hasher.write_raw(name.as_bytes());
        hasher.write_raw(&len.to_le_bytes());
        Self(hasher)
    }

    pub(crate) fn update(&mut self, payload: &[u8]) {
        self.0.write_raw(payload);
    }

    pub(crate) fn finish(&self) -> [u8; CHECKSUM] {
        let mut out = [0; CHECKSUM];
        out.copy_from_slice(&self.0.finish().as_bytes()[..CHECKSUM]);
        out
    }
}

pub(crate) fn encode_record(out: &mut Vec<u8>, name: Fingerprint, payload: &[u8]) {
    let len = payload.len() as u64;
    let mut hasher = RecordHasher::new(name, len);
    hasher.update(payload);
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
    out.extend_from_slice(&hasher.finish());
}

pub(crate) fn parse_record_header(bytes: &[u8; RECORD_HEADER]) -> (Fingerprint, u64) {
    let mut r = Reader(bytes);
    let name = Fingerprint::from_bytes(r.array().expect("header has a name"));
    (name, r.u64().expect("header has a length"))
}

/// Where the payload lies in `record`, if `record` is exactly one valid record named `name`.
pub(crate) fn record_payload(record: &[u8], name: Fingerprint) -> Option<Range<usize>> {
    let header: &[u8; RECORD_HEADER] = record.get(..RECORD_HEADER)?.try_into().ok()?;
    let (stored, len) = parse_record_header(header);
    let end = RECORD_HEADER.checked_add(usize::try_from(len).ok()?)?;
    if stored != name || record.len() != end.checked_add(CHECKSUM)? {
        return None;
    }
    let mut hasher = RecordHasher::new(name, len);
    hasher.update(&record[RECORD_HEADER..end]);
    (hasher.finish()[..] == record[end..]).then_some(RECORD_HEADER..end)
}

/// The records of a sealed segment as listed in its index file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SegmentIndex {
    /// Length of the segment the index describes.
    pub(crate) len: u64,
    pub(crate) records: Vec<(Fingerprint, u64)>,
}

pub(crate) fn encode_index(id: u64, len: u64, records: &[(Fingerprint, u64)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(28 + records.len() * 40 + 32);
    out.extend_from_slice(INDEX_MAGIC);
    out.extend_from_slice(&FORMAT.to_le_bytes());
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(records.len() as u64).to_le_bytes());
    for (name, len) in records {
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&len.to_le_bytes());
    }
    seal_with_checksum(out, INDEX_DOMAIN)
}

/// Decodes the index file of segment `id`. Anything that is not exactly such a file, with
/// records that fill the segment length it states, is rejected.
pub(crate) fn decode_index(bytes: &[u8], id: u64) -> Option<SegmentIndex> {
    let mut r = Reader(checked_body(bytes, INDEX_DOMAIN)?);
    if r.take(4)? != INDEX_MAGIC || r.u32()? != FORMAT || r.u64()? != id {
        return None;
    }
    let len = r.u64()?;
    let count = r.u64()?;
    if count.checked_mul(40)? != r.0.len() as u64 || count > u64::from(u32::MAX) {
        return None;
    }
    let mut records = Vec::with_capacity(usize::try_from(count).ok()?);
    let mut end = SEGMENT_HEADER;
    for _ in 0..count {
        let name = Fingerprint::from_bytes(r.array()?);
        let record_len = r.u64()?;
        end = end.checked_add(record_len)?.checked_add(RECORD_OVERHEAD)?;
        records.push((name, record_len));
    }
    (end == len).then_some(SegmentIndex { len, records })
}

/// Read marks of one sealed segment.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Marks {
    pub(crate) segment: u64,
    pub(crate) records: u32,
    pub(crate) words: Vec<u64>,
}

pub(crate) fn encode_marks(marks: &[Marks]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MARKS_MAGIC);
    out.extend_from_slice(&FORMAT.to_le_bytes());
    out.extend_from_slice(&(marks.len() as u64).to_le_bytes());
    for segment in marks {
        debug_assert_eq!(segment.words.len(), word_count(segment.records));
        out.extend_from_slice(&segment.segment.to_le_bytes());
        out.extend_from_slice(&segment.records.to_le_bytes());
        for word in &segment.words {
            out.extend_from_slice(&word.to_le_bytes());
        }
    }
    seal_with_checksum(out, MARKS_DOMAIN)
}

pub(crate) fn decode_marks(bytes: &[u8]) -> Option<Vec<Marks>> {
    let mut r = Reader(checked_body(bytes, MARKS_DOMAIN)?);
    if r.take(4)? != MARKS_MAGIC || r.u32()? != FORMAT {
        return None;
    }
    let count = r.u64()?;
    let mut marks = Vec::new();
    for _ in 0..count {
        let segment = r.u64()?;
        let records = r.u32()?;
        let words = (0..word_count(records)).map(|_| r.u64()).collect::<Option<_>>()?;
        marks.push(Marks { segment, records, words });
    }
    r.0.is_empty().then_some(marks)
}

pub(crate) fn word_count(records: u32) -> usize {
    records.div_ceil(64) as usize
}

fn seal_with_checksum(mut body: Vec<u8>, domain: &str) -> Vec<u8> {
    let checksum = Fingerprint::of_bytes(domain, &body);
    body.extend_from_slice(checksum.as_bytes());
    body
}

/// The body of `bytes` if its trailing checksum matches.
fn checked_body<'a>(bytes: &'a [u8], domain: &str) -> Option<&'a [u8]> {
    let (body, checksum) = bytes.split_at_checked(bytes.len().checked_sub(32)?)?;
    (Fingerprint::of_bytes(domain, body).as_bytes() == checksum).then_some(body)
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n)?;
        self.0 = tail;
        Some(head)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }
}
