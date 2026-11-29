//! What one handle knows about the files of a store, and how it finds an object in them.
//!
//! The catalog holds no entry per object of a sealed segment: those are looked up in the
//! runs, which stay on disk. Only unsealed segments, which are few and bounded in size, are
//! held as maps from name to location, built from their sidecars.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tx0_fingerprint::Fingerprint;

use super::disk::{self, At};
use super::format::{
    self, RECORD_HEADER, RECORD_OVERHEAD, RecordHasher, SEGMENT_HEADER, SEGMENT_HEADER_LEN, SIDECAR_ENTRY,
    parse_record_header,
};
use super::marks::ReadSet;
use super::run::{Listed, Row, Run};

pub(crate) const SEGMENT: &str = "seg";
pub(crate) const SIDECAR: &str = "ids";
pub(crate) const RUN: &str = "idx";

/// A segment holds at most this many records, so ordinals fit in a `u32`.
pub(crate) const MAX_RECORDS: usize = u32::MAX as usize;

/// Open segment files kept for reading before the oldest are closed again.
const OPEN_FILES: usize = 256;

const SCAN_BUFFER: usize = 1 << 20;

/// A record as found in a segment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry {
    pub(crate) name: Fingerprint,
    pub(crate) offset: u64,
    pub(crate) len: u64,
}

/// Where a copy of an object lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Location {
    pub(crate) segment: u64,
    /// Position of the record in its segment, which numbers its read mark.
    pub(crate) ordinal: u32,
    pub(crate) offset: u64,
    pub(crate) len: u64,
}

impl From<Listed> for Location {
    fn from(l: Listed) -> Self {
        Self { segment: l.segment, ordinal: l.ordinal, offset: l.offset, len: l.len }
    }
}

pub(crate) fn segment_path(dir: &Path, id: u64, extension: &str) -> PathBuf {
    dir.join(format!("{id:016x}.{extension}"))
}

pub(crate) fn run_path(dir: &Path, first: u64, last: u64) -> PathBuf {
    dir.join(format!("{first:016x}-{last:016x}.{RUN}"))
}

fn parse_id(hex: &str) -> Option<u64> {
    let id = u64::from_str_radix(hex, 16).ok()?;
    (hex.len() == 16 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) && id != 0)
        .then_some(id)
}

/// The files of a segments directory, by kind.
#[derive(Debug, Default)]
pub(crate) struct Listing {
    pub(crate) segments: Vec<u64>,
    pub(crate) sidecars: Vec<u64>,
    /// File names of runs.
    pub(crate) runs: Vec<String>,
    /// Files of an older layout, and temporary files.
    pub(crate) other: Vec<PathBuf>,
}

/// Lists a segments directory. A missing directory is an empty store. Names in no form of
/// ours are left alone.
pub(crate) fn list(dir: &Path) -> io::Result<Listing> {
    let mut listing = Listing::default();
    let items = match fs::read_dir(dir) {
        Ok(items) => items,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(listing),
        Err(error) => return Err(error).at(dir),
    };
    for item in items {
        let file_name = item.at(dir)?.file_name();
        let Some(name) = file_name.to_str() else { continue };
        let Some((stem, ext)) = name.split_once('.') else { continue };
        if Path::new(name).extension().is_some_and(|e| e == "tmp") {
            listing.other.push(dir.join(name));
            continue;
        }
        match ext {
            SEGMENT => listing.segments.extend(parse_id(stem)),
            SIDECAR => listing.sidecars.extend(parse_id(stem)),
            RUN => {
                if let Some((first, last)) = stem.split_once('-')
                    && parse_id(first).is_some()
                    && parse_id(last).is_some()
                {
                    listing.runs.push(name.to_owned());
                } else if parse_id(stem).is_some() {
                    // An index file of the first layout.
                    listing.other.push(dir.join(name));
                }
            }
            _ => {}
        }
    }
    listing.segments.sort_unstable();
    listing.sidecars.sort_unstable();
    listing.runs.sort_unstable();
    Ok(listing)
}

/// Whether `run` lists the segments its file name gives, from the first to the last. The
/// table of segments is checked only by the checksum, which opening does not read: a damaged
/// table could claim a segment that another run lists, or one that is still being written.
pub(crate) fn named_by(run: &Run, name: &str) -> bool {
    let Some((first, last)) = name.split_once('.').and_then(|(stem, _)| stem.split_once('-')) else {
        return false;
    };
    let ids = (run.rows.first().map(|r| r.id), run.rows.last().map(|r| r.id));
    ids == (parse_id(first), parse_id(last))
}

/// Opens sealed segment `id` for reading and returns it with its length, if it exists,
/// whatever its header holds: every record in it is verified on its own, so a damaged header
/// costs none of them.
pub(crate) fn open_sealed(dir: &Path, id: u64) -> io::Result<Option<(File, u64)>> {
    match disk::retry_pending(|| File::open(segment_path(dir, id, SEGMENT))) {
        Ok(file) => {
            let len = file.metadata()?.len();
            Ok(Some((file, len)))
        }
        Err(error) if disk::gone(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Opens segment `id` for reading and returns it with its length, if it exists and starts
/// with its own header. A segment that a writer has only just created may not have one yet.
pub(crate) fn open_segment(dir: &Path, id: u64) -> io::Result<Option<(File, u64)>> {
    let path = segment_path(dir, id, SEGMENT);
    let file = match disk::retry_pending(|| File::open(&path)) {
        Ok(file) => file,
        Err(error) if disk::gone(&error) => return Ok(None),
        Err(error) => return Err(error).at(&path),
    };
    let len = file.metadata().at(&path)?.len();
    let mut header = [0; SEGMENT_HEADER_LEN];
    match disk::read_exact_at(&file, &mut header, 0) {
        Ok(()) if header == format::segment_header(id) => Ok(Some((file, len))),
        Ok(()) => Ok(None),
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(None),
        Err(error) => Err(error).at(&path),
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

/// Hands each valid record between `start` and `end` with its payload to `f`, front to back,
/// and stops at the first record that is incomplete or does not match its checksum.
pub(crate) fn scan_payloads(
    file: &File,
    start: u64,
    end: u64,
    mut f: impl FnMut(Entry, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut reader = BufReader::with_capacity(SCAN_BUFFER, Positioned { file, offset: start, end });
    let mut payload = Vec::new();
    let mut offset = start;
    loop {
        let mut header = [0; RECORD_HEADER];
        if !fill(&mut reader, &mut header)? {
            return Ok(());
        }
        let (name, len) = parse_record_header(&header);
        if len.checked_add(RECORD_OVERHEAD).is_none_or(|size| size > end.saturating_sub(offset)) {
            return Ok(());
        }
        payload.clear();
        payload.resize(usize::try_from(len).map_err(|_| ErrorKind::OutOfMemory)?, 0);
        let mut checksum = [0; 16];
        if !fill(&mut reader, &mut payload)? || !fill(&mut reader, &mut checksum)? {
            return Ok(());
        }
        let mut hasher = RecordHasher::new(name, len);
        hasher.update(&payload);
        if checksum != hasher.finish() {
            return Ok(());
        }
        f(Entry { name, offset, len }, &payload)?;
        offset += RECORD_OVERHEAD + len;
    }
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

/// Reads and verifies the record at `location` into `buf`, and returns where its payload lies
/// in `buf`. `None` if it is not a valid record named `name`.
pub(crate) fn read_record_into(
    file: &File,
    location: Location,
    name: Fingerprint,
    buf: &mut Vec<u8>,
) -> io::Result<Option<std::ops::Range<usize>>> {
    let size = location
        .len
        .checked_add(RECORD_OVERHEAD)
        .and_then(|size| usize::try_from(size).ok())
        .ok_or(ErrorKind::OutOfMemory)?;
    buf.clear();
    buf.resize(size, 0);
    match disk::read_exact_at(file, buf, location.offset) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    Ok(format::record_payload(buf, name))
}

/// Reads and verifies the record at `location`, and returns its payload.
pub(crate) fn read_record(file: &File, location: Location, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
    let mut record = Vec::new();
    Ok(read_record_into(file, location, name, &mut record)?.map(|payload| {
        record.copy_within(payload.clone(), 0);
        record.truncate(payload.len());
        record
    }))
}

/// Names are already uniform hashes, so their first eight bytes serve as the hash of a map.
/// Hashing them again with `SipHash` took a third of the processor time of a hook on a tree
/// whose last check left many records in unsealed segments (webpack).
pub(crate) type NameHash = std::hash::BuildHasherDefault<NameHasher>;

/// The hasher of [`NameHash`].
#[derive(Debug, Default)]
pub(crate) struct NameHasher(u64);

impl std::hash::Hasher for NameHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut word = [0u8; 8];
        let n = bytes.len().min(8);
        word[..n].copy_from_slice(&bytes[..n]);
        self.0 ^= u64::from_le_bytes(word);
    }

    fn write_usize(&mut self, n: usize) {
        // The length prefix of a name is always the same.
        self.0 = self.0.rotate_left(17) ^ n as u64;
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// An unsealed segment as far as this handle has read its sidecar.
pub(crate) struct Active {
    pub(crate) file: Arc<File>,
    pub(crate) entries: HashMap<Fingerprint, Location, NameHash>,
    pub(crate) records: u32,
    /// End of the last record listed.
    pub(crate) end: u64,
    /// Bytes of the sidecar read so far; `None` if the segment has no sidecar and was scanned.
    pub(crate) sidecar: Option<u64>,
    /// The segment this handle writes; its entries are added as records are appended.
    pub(crate) own: bool,
}

impl Active {
    pub(crate) fn new(file: File) -> Self {
        Self {
            file: Arc::new(file),
            entries: HashMap::default(),
            records: 0,
            end: SEGMENT_HEADER,
            sidecar: Some(0),
            own: false,
        }
    }

    pub(crate) fn add(&mut self, id: u64, name: Fingerprint, len: u64) {
        let location = Location { segment: id, ordinal: self.records, offset: self.end, len };
        self.entries.insert(name, location);
        self.records += 1;
        self.end += RECORD_OVERHEAD + len;
    }

    /// Reads what was appended to the sidecar since the last time, keeping only entries
    /// whose records lie within the segment. Without a sidecar, scans the segment.
    pub(crate) fn catch_up(&mut self, dir: &Path, id: u64) -> io::Result<()> {
        let file_len = self.file.metadata()?.len();
        let Some(read) = self.sidecar else { return Ok(()) };
        let bytes = match disk::retry_pending(|| fs::read(segment_path(dir, id, SIDECAR))) {
            Ok(bytes) => bytes,
            Err(error) if disk::gone(&error) => {
                if read == 0 {
                    let (entries, _) = scan(&self.file, SEGMENT_HEADER, file_len)?;
                    for entry in entries {
                        self.add(id, entry.name, entry.len);
                    }
                    self.sidecar = None;
                }
                return Ok(());
            }
            Err(error) => return Err(error).at(&segment_path(dir, id, SIDECAR)),
        };
        let start = usize::try_from(read).unwrap_or(usize::MAX).min(bytes.len());
        let mut consumed = read;
        for (name, len) in format::decode_sidecar(&bytes[start..]) {
            if self
                .end
                .checked_add(RECORD_OVERHEAD)
                .and_then(|e| e.checked_add(len))
                .is_none_or(|e| e > file_len)
            {
                break;
            }
            self.add(id, name, len);
            consumed += SIDECAR_ENTRY as u64;
        }
        self.sidecar = Some(consumed);
        Ok(())
    }
}

/// A run as the catalog holds it.
pub(crate) struct RunFile {
    pub(crate) name: String,
    pub(crate) run: Arc<Run>,
}

/// The files of a store as one handle sees them.
#[derive(Default)]
pub(crate) struct Catalog {
    /// Runs in use, newest first; no two list the same segment.
    pub(crate) runs: Vec<RunFile>,
    /// Sealed segments and the run that lists each.
    pub(crate) sealed: BTreeMap<u64, Row>,
    pub(crate) active: BTreeMap<u64, Active>,
    /// Read marks of sealed segments, made on the first read.
    pub(crate) reads: BTreeMap<u64, Arc<ReadSet>>,
    /// Records that failed verification, by segment and offset.
    pub(crate) bad: HashSet<(u64, u64)>,
}

impl Catalog {
    /// Copies of `name`: in unsealed segments, newest first, then in runs.
    pub(crate) fn locate(&self, name: &Fingerprint) -> Vec<Location> {
        let mut found = Vec::new();
        for active in self.active.values().rev() {
            if let Some(&location) = active.entries.get(name) {
                found.push(location);
            }
        }
        for run in &self.runs {
            found.extend(
                run.run.find(name).filter(|l| self.sealed.contains_key(&l.segment)).map(Location::from),
            );
        }
        found.retain(|l| !self.bad.contains(&(l.segment, l.offset)));
        found
    }

    pub(crate) fn contains(&self, name: &Fingerprint) -> bool {
        !self.locate(name).is_empty()
    }

    /// The read marks of sealed segment `id`, made if needed.
    pub(crate) fn read_set(&mut self, id: u64) -> Option<Arc<ReadSet>> {
        let records = self.sealed.get(&id)?.records;
        Some(Arc::clone(self.reads.entry(id).or_insert_with(|| Arc::new(ReadSet::new(records)))))
    }

    /// Bytes on disk: segments and runs. Sidecars are left out; they go away when their
    /// segment is sealed.
    pub(crate) fn bytes(&self) -> u64 {
        self.sealed.values().map(|row| row.len).sum::<u64>()
            + self.active.values().map(|a| a.end).sum::<u64>()
            + self.runs.iter().map(|r| r.run.file_len()).sum::<u64>()
    }

    /// The run that lists sealed segment `id`.
    pub(crate) fn run_of(&self, id: u64) -> Option<&Arc<Run>> {
        self.runs.iter().find(|r| r.run.rows.binary_search_by_key(&id, |row| row.id).is_ok()).map(|r| &r.run)
    }

    /// Brings the catalog up to date with the directory. Runs, segments and sidecars that
    /// are known are kept; sidecars are read on from where they were left.
    pub(crate) fn refresh(&mut self, dir: &Path) -> io::Result<Listing> {
        let listing = list(dir)?;
        let mut known: HashMap<String, Arc<Run>> = self.runs.drain(..).map(|r| (r.name, r.run)).collect();
        let mut candidates = Vec::new();
        for name in &listing.runs {
            let path = dir.join(name);
            let len = fs::metadata(&path).map(|m| m.len()).ok();
            // A run is replaced only by renaming a larger one over it.
            let run = match known.remove(name) {
                Some(run) if Some(run.file_len()) == len => Some(run),
                _ => match disk::retry_pending(|| File::open(&path)) {
                    Ok(file) => Run::open(&file).at(&path)?.filter(|run| named_by(run, name)).map(Arc::new),
                    Err(error) if disk::gone(&error) => None,
                    Err(error) => return Err(error).at(&path),
                },
            };
            if let Some(run) = run {
                candidates.push(RunFile { name: name.clone(), run });
            }
        }
        // Larger runs first: a merged run replaces the runs it was made from, which may
        // still be there for a moment.
        candidates.sort_by(|a, b| b.run.rows.len().cmp(&a.run.rows.len()).then(b.name.cmp(&a.name)));
        let segments: HashSet<u64> = listing.segments.iter().copied().collect();
        // A run that was removed while its segments are still there stays in use, after all
        // runs on disk: it was damaged or deleted from outside, and its map still holds it.
        let mut vanished: Vec<RunFile> = known
            .into_iter()
            .filter(|(name, run)| !listing.runs.contains(name) && run.ids().any(|id| segments.contains(&id)))
            .map(|(name, run)| RunFile { name, run })
            .collect();
        vanished.sort_by(|a, b| b.run.rows.len().cmp(&a.run.rows.len()).then(b.name.cmp(&a.name)));
        candidates.extend(vanished);
        let mut sealed = BTreeMap::new();
        let mut runs = Vec::new();
        for candidate in candidates {
            if candidate.run.ids().any(|id| sealed.contains_key(&id)) {
                continue;
            }
            for row in &candidate.run.rows {
                if segments.contains(&row.id) {
                    sealed.insert(row.id, *row);
                }
            }
            runs.push(candidate);
        }
        // Newest first, so that lookups find the current copy of an object first.
        runs.sort_by_key(|r| std::cmp::Reverse(r.run.rows.last().map_or(0, |row| row.id)));
        self.runs = runs;
        self.sealed = sealed;
        self.reads.retain(|id, _| self.sealed.contains_key(id));
        self.bad.retain(|(id, _)| segments.contains(id));
        self.active.retain(|id, active| active.own || segments.contains(id) && !self.sealed.contains_key(id));
        for &id in &listing.segments {
            if self.sealed.contains_key(&id) {
                continue;
            }
            if let Some(active) = self.active.get_mut(&id) {
                if !active.own {
                    active.catch_up(dir, id)?;
                }
                continue;
            }
            let Some((file, _)) = open_segment(dir, id)? else { continue };
            let mut active = Active::new(file);
            active.catch_up(dir, id)?;
            self.active.insert(id, active);
        }
        Ok(listing)
    }
}

/// Open segment files for reading, shared by the threads of a handle.
#[derive(Default)]
pub(crate) struct Files {
    open: Mutex<HashMap<u64, Arc<File>>>,
}

impl Files {
    /// A handle on sealed segment `id`, or `None` if it is gone.
    pub(crate) fn get(&self, dir: &Path, id: u64) -> io::Result<Option<Arc<File>>> {
        if let Some(file) = super::lock(&self.open).get(&id) {
            return Ok(Some(Arc::clone(file)));
        }
        let path = segment_path(dir, id, SEGMENT);
        let file = match disk::retry_pending(|| File::open(&path)) {
            Ok(file) => Arc::new(file),
            Err(error) if disk::gone(&error) => return Ok(None),
            Err(error) => return Err(error).at(&path),
        };
        let mut open = super::lock(&self.open);
        if open.len() >= OPEN_FILES {
            open.clear();
        }
        Ok(Some(Arc::clone(open.entry(id).or_insert(file))))
    }

    pub(crate) fn forget(&self, id: u64) {
        super::lock(&self.open).remove(&id);
    }
}
