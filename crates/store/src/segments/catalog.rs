//! Where objects live, and how that is recovered from the segment files.

use std::collections::hash_map::Entry as Slot;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{self, BufReader, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

use super::disk;
use super::format::{
    self, RECORD_HEADER, RECORD_OVERHEAD, RecordHasher, SEGMENT_HEADER, SEGMENT_HEADER_LEN,
    parse_record_header,
};
use super::marks::ReadSet;

pub(crate) const SEGMENT: &str = "seg";
pub(crate) const INDEX: &str = "idx";

/// A segment holds at most this many records, so ordinals fit in a `u32`.
pub(crate) const MAX_RECORDS: usize = u32::MAX as usize;

const SCAN_BUFFER: usize = 1 << 20;

/// A record as found in a segment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry {
    pub(crate) name: Fingerprint,
    pub(crate) offset: u64,
    pub(crate) len: u64,
}

/// Where the current copy of an object lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Location {
    pub(crate) segment: u64,
    /// Position of the record in its segment, which numbers its read mark.
    pub(crate) ordinal: u32,
    pub(crate) offset: u64,
    pub(crate) len: u64,
}

pub(crate) struct Segment {
    /// A handle for positioned reads only. It keeps the data readable after the file is
    /// deleted, until the last reader lets go of it.
    pub(crate) file: Arc<File>,
    /// End of the last valid record.
    pub(crate) len: u64,
    pub(crate) records: u32,
    /// Size of the index file, or zero if the segment has none.
    pub(crate) index_len: u64,
    /// Present exactly when the segment is sealed.
    pub(crate) reads: Option<Arc<ReadSet>>,
}

impl Segment {
    pub(crate) fn new(file: File) -> Self {
        Self { file: Arc::new(file), len: SEGMENT_HEADER, records: 0, index_len: 0, reads: None }
    }

    pub(crate) fn seal(&mut self, index_len: u64) {
        self.index_len = index_len;
        self.reads = Some(Arc::new(ReadSet::new(self.records)));
    }
}

/// The segments of a store and the location of every object in them.
#[derive(Default)]
pub(crate) struct State {
    pub(crate) index: HashMap<Fingerprint, Location>,
    pub(crate) segments: BTreeMap<u64, Segment>,
}

impl State {
    /// Adds records found in segment `id` after the ones it already has. Where an object is
    /// also known from a newer segment, the newer copy stays current: older copies are the
    /// ones a collection is about to delete.
    pub(crate) fn add_records(&mut self, id: u64, entries: &[Entry]) {
        let Some(segment) = self.segments.get_mut(&id) else { return };
        for entry in entries {
            let location =
                Location { segment: id, ordinal: segment.records, offset: entry.offset, len: entry.len };
            segment.records += 1;
            segment.len = entry.offset + RECORD_OVERHEAD + entry.len;
            match self.index.entry(entry.name) {
                Slot::Occupied(mut slot) if slot.get().segment <= id => {
                    slot.insert(location);
                }
                Slot::Occupied(_) => {}
                Slot::Vacant(slot) => {
                    slot.insert(location);
                }
            }
        }
    }

    /// Forgets a segment and every object whose current copy is in it. If `names` lists the
    /// segment's records, this takes time in proportion to them rather than to the store.
    pub(crate) fn remove_segment(&mut self, id: u64, names: &[Fingerprint]) {
        let Some(segment) = self.segments.remove(&id) else { return };
        if names.len() == segment.records as usize {
            for name in names {
                if self.index.get(name).is_some_and(|location| location.segment == id) {
                    self.index.remove(name);
                }
            }
        } else {
            self.index.retain(|_, location| location.segment != id);
        }
    }

    /// Bytes on disk: segments and their index files.
    pub(crate) fn bytes(&self) -> u64 {
        self.segments.values().map(|segment| segment.len + segment.index_len).sum()
    }
}

pub(crate) fn path(dir: &Path, id: u64, extension: &str) -> PathBuf {
    dir.join(format!("{id:016x}.{extension}"))
}

/// Ids of the files with `extension` in `dir`, ascending. Names in any other form are not
/// ours and are left alone, and so are the ids 0 and `u64::MAX`, which leave no room below
/// or above.
pub(crate) fn list(dir: &Path, extension: &str) -> io::Result<Vec<u64>> {
    let mut ids = Vec::new();
    for item in fs::read_dir(dir)? {
        let name = item?.file_name();
        let Some((hex, ext)) = name.to_str().and_then(|name| name.split_once('.')) else { continue };
        if ext == extension
            && let Ok(id) = u64::from_str_radix(hex, 16)
            && format!("{id:016x}") == hex
            && id != 0
            && id != u64::MAX
        {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    Ok(ids)
}

/// Opens segment `id` for reading and returns it with its length, if it exists and starts
/// with its own header. A segment the writer has only just created may not have one yet.
pub(crate) fn open_segment(dir: &Path, id: u64) -> io::Result<Option<(File, u64)>> {
    let file = match File::open(path(dir, id, SEGMENT)) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let len = file.metadata()?.len();
    let mut header = [0; SEGMENT_HEADER_LEN];
    match disk::read_exact_at(&file, &mut header, 0) {
        Ok(()) if header == format::segment_header(id) => Ok(Some((file, len))),
        Ok(()) => Ok(None),
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(None),
        Err(error) => Err(error),
    }
}

/// The valid records between `start` and `end`, and the end of the last one. The scan stops
/// at the first record that is incomplete or does not match its checksum.
pub(crate) fn scan(file: &File, start: u64, end: u64) -> io::Result<(Vec<Entry>, u64)> {
    let mut reader = BufReader::with_capacity(SCAN_BUFFER, Positioned { file, offset: start, end });
    let mut chunk = vec![0; 64 << 10];
    let mut entries = Vec::new();
    let mut offset = start;
    while entries.len() < MAX_RECORDS {
        let mut header = [0; RECORD_HEADER];
        if !fill(&mut reader, &mut header)? {
            break;
        }
        let (name, len) = parse_record_header(&header);
        if len.checked_add(RECORD_OVERHEAD).is_none_or(|size| size > end.saturating_sub(offset)) {
            break;
        }
        let mut hasher = RecordHasher::new(name, len);
        let mut left = len;
        let mut complete = true;
        while left > 0 && complete {
            let n = chunk.len().min(usize::try_from(left).unwrap_or(usize::MAX));
            complete = fill(&mut reader, &mut chunk[..n])?;
            hasher.update(&chunk[..n]);
            left -= n as u64;
        }
        let mut checksum = [0; 16];
        if !complete || !fill(&mut reader, &mut checksum)? || checksum != hasher.finish() {
            break;
        }
        entries.push(Entry { name, offset, len });
        offset += RECORD_OVERHEAD + len;
    }
    Ok((entries, offset))
}

/// Fills `buf`, or returns `false` if the data ends first.
fn fill(reader: &mut impl Read, buf: &mut [u8]) -> io::Result<bool> {
    match reader.read_exact(buf) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

/// Sequential reads over a range of a shared file, through positioned reads.
struct Positioned<'a> {
    file: &'a File,
    offset: u64,
    end: u64,
}

impl Read for Positioned<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = usize::try_from(self.end.saturating_sub(self.offset)).unwrap_or(usize::MAX);
        let want = buf.len().min(left);
        if want == 0 {
            return Ok(0);
        }
        let n = disk::read_at(self.file, &mut buf[..want], self.offset)?;
        self.offset += n as u64;
        Ok(n)
    }
}

/// The records of a sealed segment.
pub(crate) struct Sealed {
    pub(crate) entries: Vec<Entry>,
    pub(crate) len: u64,
    /// Size of the index file the records came from, or zero if the segment was scanned.
    pub(crate) index_len: u64,
}

/// Reads the records of sealed segment `id` from its index file, or scans the segment when
/// the index file is missing, damaged or describes more than `len` bytes.
pub(crate) fn load_sealed(dir: &Path, id: u64, file: &File, len: u64) -> io::Result<Sealed> {
    match fs::read(path(dir, id, INDEX)) {
        Ok(bytes) => {
            if let Some(index) = format::decode_index(&bytes, id)
                && index.len <= len
            {
                let mut offset = SEGMENT_HEADER;
                let entries = index
                    .records
                    .into_iter()
                    .map(|(name, len)| {
                        let entry = Entry { name, offset, len };
                        offset += RECORD_OVERHEAD + len;
                        entry
                    })
                    .collect();
                return Ok(Sealed { entries, len: index.len, index_len: bytes.len() as u64 });
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let (entries, len) = scan(file, SEGMENT_HEADER, len)?;
    Ok(Sealed { entries, len, index_len: 0 })
}

/// Reads and verifies the record at `location`. Returns `None` if it is not a valid record
/// named `name`.
pub(crate) fn read_record(file: &File, location: Location, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
    let size = location
        .len
        .checked_add(RECORD_OVERHEAD)
        .and_then(|size| usize::try_from(size).ok())
        .ok_or(ErrorKind::OutOfMemory)?;
    let mut record = vec![0; size];
    match disk::read_exact_at(file, &mut record, location.offset) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    Ok(format::record_payload(&record, name).map(|payload| {
        record.copy_within(payload.clone(), 0);
        record.truncate(payload.len());
        record
    }))
}
