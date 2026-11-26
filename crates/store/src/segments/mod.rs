//! Objects packed into append-only segment files.
//!
//! Layout under the root:
//!
//! ```text
//! lock                     held by the writing process
//! segments/<id>.seg        records, appended in order
//! segments/<id>.idx        the list of records of a sealed segment
//! marks/<pid>-<n>          read marks of one process
//! ```
//!
//! Segment ids are 16 hex digits and only grow. The segment with the highest id is the active
//! one, and the only one that changes; every other segment is sealed. Once a segment reaches
//! the configured size, the writer syncs it, writes its index file, and only then creates the
//! next segment. Anyone who sees a newer segment may therefore rely on the older ones being
//! complete and listed in their index files.
//!
//! One process writes, holding an exclusive lock on `lock`; the operating system releases the
//! lock when that process ends in any way, so there is no stale lock to detect. Any number of
//! [`SegmentReader`]s, in this process or others, read concurrently: they need no lock because
//! records are immutable, they read through positioned reads on shared handles, and a
//! segment's data stays readable through an open handle after a collection deletes the file.
//!
//! A crash leaves at worst a torn record at the end of the active segment, a next segment
//! without its header, a missing index file, or files of a collection that did not finish.
//! Each is detected when the writer next opens: a torn record fails its checksum and the
//! segment is sealed before it, a segment without a valid header holds nothing and is
//! removed, and an index file that does not match is rebuilt by scanning. Nothing a reader
//! may have read is ever overwritten, and segment ids are never reused. A collection copies
//! what it keeps and syncs the copies before it deletes the source, so an object it keeps
//! survives a crash at any step. Objects that were never synced may be lost to a power
//! failure, but nothing that is read back can be wrong: every read checks the record's name
//! and checksum.

use std::collections::HashSet;
use std::fmt;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use tx0_fingerprint::Fingerprint;

use crate::Store;

mod catalog;
mod disk;
mod format;
mod marks;
#[cfg(test)]
mod tests;

use catalog::{Entry, INDEX, Location, MAX_RECORDS, SEGMENT, Segment, State};
use format::{RECORD_OVERHEAD, SEGMENT_HEADER};
use marks::MarkLog;

/// The append buffer keeps at most this much memory between writes.
const BUFFER_KEEP: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// A segment is sealed when the next record would grow it beyond this size. A record
    /// larger than this gets a segment of its own.
    pub segment_size: u64,
    /// When sealing a segment leaves more bytes on disk than this, the writer collects down
    /// to it. The default of 20 GiB suits most machines; on small disks, pass 10 % of the
    /// file system instead.
    pub budget: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self { segment_size: 64 << 20, budget: 20 << 30 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub objects: u64,
    pub segments: u64,
    /// Bytes of segments and index files.
    pub bytes: u64,
}

/// What a collection did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Collected {
    /// Segments deleted.
    pub segments: u64,
    /// Objects copied into the active segment because they were read or pinned.
    pub kept: u64,
    /// Objects deleted.
    pub dropped: u64,
}

/// The store, opened by the one process that writes.
///
/// All methods take `&self` and may be called from many threads. Appends, seals, pins and
/// collections are serialized among themselves; reads run in parallel with all of them.
pub struct SegmentStore {
    shared: Shared,
    writer: Mutex<Writer>,
    config: Config,
    _lock: File,
}

impl SegmentStore {
    /// Opens the store at `root` for writing, creating it if needed, and repairs what a crash
    /// may have left behind.
    ///
    /// # Errors
    ///
    /// With [`ErrorKind::WouldBlock`] if another handle, in this process or another, has the
    /// store open for writing, and on file system errors. A child process shares the lock of
    /// its parent until it starts its program, so in a process that spawns others, opening
    /// right after a handle was dropped can briefly fail this way.
    pub fn open(root: &Path, config: Config) -> io::Result<Self> {
        let shared = Shared::new(root)?;
        let lock = lock_writer(root)?;
        remove_temporary(&shared.dir)?;
        remove_temporary(shared.marks.dir())?;
        let writer = recover(&shared)?;
        shared.marks.consolidate(&shared.state)?;
        Ok(Self { shared, writer: Mutex::new(writer), config, _lock: lock })
    }

    /// Stores bytes under [`Store::name_of`] and returns that name.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn put(&self, bytes: &[u8]) -> io::Result<Fingerprint> {
        let name = Store::name_of(bytes);
        self.insert(name, bytes)?;
        Ok(name)
    }

    /// Stores bytes under a name of the caller's choosing. A name stands for one object for
    /// as long as the object is present: if `name` is present, this does nothing.
    ///
    /// # Errors
    ///
    /// On file system errors, including those of a collection that sealing started.
    pub fn insert(&self, name: Fingerprint, bytes: &[u8]) -> io::Result<()> {
        if self.shared.contains(name) {
            return Ok(());
        }
        let mut writer = lock(&self.writer);
        if self.shared.contains(name) {
            return Ok(());
        }
        let sealed = writer.append(&self.shared, self.config.segment_size, name, bytes)?;
        if sealed && read(&self.shared.state).bytes() > self.config.budget {
            self.collect_locked(&mut writer, self.config.budget)?;
        }
        Ok(())
    }

    /// Reads an object. Returns `None` if it is not present, or if its record is damaged, in
    /// which case it is forgotten so that it can be stored again.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn get(&self, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
        self.shared.get(name)
    }

    #[must_use]
    pub fn contains(&self, name: Fingerprint) -> bool {
        self.shared.contains(name)
    }

    /// Protects `name` from collection until it is unpinned, whether or not it is present now.
    /// Returns whether it is present; if so, it stays present. Pins live in memory and end
    /// with the store handle.
    pub fn pin(&self, name: Fingerprint) -> bool {
        lock(&self.writer).pins.insert(name);
        self.shared.contains(name)
    }

    pub fn unpin(&self, name: Fingerprint) {
        lock(&self.writer).pins.remove(&name);
    }

    /// Deletes sealed segments, oldest first, until the store takes at most `budget` bytes.
    /// Objects of a deleted segment that were read since it was sealed, or that are pinned,
    /// are first copied into the active segment.
    ///
    /// If that is not enough, because so much was read, the segments that hold those copies
    /// are collected as well, this time keeping only pinned objects. The store then exceeds
    /// the budget only by its active segment and what is pinned.
    ///
    /// # Errors
    ///
    /// On file system errors. Objects that are kept survive an error or a crash at any step.
    pub fn collect(&self, budget: u64) -> io::Result<Collected> {
        let mut writer = lock(&self.writer);
        self.collect_locked(&mut writer, budget)
    }

    fn collect_locked(&self, writer: &mut Writer, budget: u64) -> io::Result<Collected> {
        self.shared.marks.consolidate(&self.shared.state)?;
        let mut collected = Collected::default();
        // The first round takes the segments sealed before it began. The second also takes
        // the segment that was active when it began, since the first round may have sealed
        // it; segments after that one hold nothing but the pinned copies it made itself.
        for keep_read in [true, false] {
            let last = if keep_read { writer.id - 1 } else { writer.id };
            loop {
                let oldest = read(&self.shared.state).segments.keys().next().copied();
                let Some(id) = oldest.filter(|&id| id <= last && id < writer.id) else { break };
                if read(&self.shared.state).bytes() <= budget {
                    return Ok(collected);
                }
                self.collect_segment(writer, id, keep_read, &mut collected)?;
            }
        }
        Ok(collected)
    }

    fn collect_segment(
        &self,
        writer: &mut Writer,
        id: u64,
        keep_read: bool,
        collected: &mut Collected,
    ) -> io::Result<()> {
        let shared = &self.shared;
        let Some((file, reads, len, records)) = read(&shared.state)
            .segments
            .get(&id)
            .map(|segment| (Arc::clone(&segment.file), segment.reads.clone(), segment.len, segment.records))
        else {
            return Ok(());
        };
        let entries = catalog::load_sealed(&shared.dir, id, &file, len)?.entries;
        let mut listed: Vec<(Fingerprint, Location)> = if entries.len() == records as usize {
            (0..)
                .zip(&entries)
                .map(|(ordinal, e)| (e.name, Location { segment: id, ordinal, offset: e.offset, len: e.len }))
                .collect()
        } else {
            // The files were damaged since they were loaded; the catalog still knows the records.
            let state = read(&shared.state);
            state.index.iter().filter(|(_, l)| l.segment == id).map(|(&name, &l)| (name, l)).collect()
        };
        listed.sort_unstable_by_key(|(_, location)| location.ordinal);
        for &(name, location) in &listed {
            // Skip records that are not the current copy, such as those left by a collection
            // that a crash interrupted.
            if read(&shared.state).index.get(&name) != Some(&location) {
                continue;
            }
            let keep = writer.pins.contains(&name)
                || keep_read && reads.as_ref().is_some_and(|reads| reads.is_marked(location.ordinal));
            if keep && let Some(payload) = catalog::read_record(&file, location, name)? {
                writer.append(shared, self.config.segment_size, name, &payload)?;
                collected.kept += 1;
            } else {
                collected.dropped += 1;
            }
        }
        disk::sync(&writer.file)?;
        let names: Vec<Fingerprint> = listed.iter().map(|(name, _)| *name).collect();
        write(&shared.state).remove_segment(id, &names);
        disk::remove(&catalog::path(&shared.dir, id, SEGMENT))?;
        disk::remove(&catalog::path(&shared.dir, id, INDEX))?;
        collected.segments += 1;
        Ok(())
    }

    /// Makes every object stored so far durable, and writes out read marks.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn sync(&self) -> io::Result<()> {
        disk::sync(&lock(&self.writer).file)?;
        self.shared.marks.flush(&self.shared.state)
    }

    #[must_use]
    pub fn stats(&self) -> Stats {
        self.shared.stats()
    }
}

impl Drop for SegmentStore {
    fn drop(&mut self) {
        // Errors cannot be reported here; `sync` is the way to see them.
        let _ = disk::sync(&lock(&self.writer).file);
        let _ = self.shared.marks.flush(&self.shared.state);
    }
}

impl fmt::Debug for SegmentStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SegmentStore")
            .field("root", &self.shared.root)
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

/// A read-only view of a store that another handle may be writing.
///
/// A reader sees the objects that were present when it was opened or last refreshed, minus
/// those that turn out to be damaged.
pub struct SegmentReader {
    shared: Shared,
    refreshing: Mutex<()>,
}

impl SegmentReader {
    /// # Errors
    ///
    /// On file system errors.
    pub fn open(root: &Path) -> io::Result<Self> {
        let reader = Self { shared: Shared::new(root)?, refreshing: Mutex::new(()) };
        reader.refresh()?;
        Ok(reader)
    }

    /// Catches up with the writer: reads records appended since the last refresh, loads new
    /// segments and forgets collected ones.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn refresh(&self) -> io::Result<()> {
        let _refreshing = lock(&self.refreshing);
        let dir = &self.shared.dir;
        let state = &self.shared.state;
        let ids = catalog::list(dir, SEGMENT)?;
        let newest = ids.last().copied();
        for &id in &ids {
            let sealed = Some(id) != newest;
            let known =
                read(state).segments.get(&id).map(|s| (Arc::clone(&s.file), s.len, s.reads.is_some()));
            match known {
                Some((_, _, true)) => {}
                Some((file, len, false)) => {
                    let (entries, _) = catalog::scan(&file, len, file.metadata()?.len())?;
                    let index_len = if sealed { index_file_len(dir, id) } else { 0 };
                    let mut state = write(state);
                    state.add_records(id, &entries);
                    if sealed && let Some(segment) = state.segments.get_mut(&id) {
                        segment.seal(index_len);
                    }
                }
                None => {
                    let Some((file, file_len)) = catalog::open_segment(dir, id)? else { continue };
                    let (entries, index_len) = if sealed {
                        let sealed = catalog::load_sealed(dir, id, &file, file_len)?;
                        (sealed.entries, sealed.index_len)
                    } else {
                        (catalog::scan(&file, SEGMENT_HEADER, file_len)?.0, 0)
                    };
                    let mut state = write(state);
                    state.segments.insert(id, Segment::new(file));
                    state.add_records(id, &entries);
                    if sealed && let Some(segment) = state.segments.get_mut(&id) {
                        segment.seal(index_len);
                    }
                }
            }
        }
        // Forget collected segments last, once the copies they made are known.
        let mut state = write(state);
        let gone: Vec<u64> =
            state.segments.keys().copied().filter(|id| ids.binary_search(id).is_err()).collect();
        for id in gone {
            state.remove_segment(id, &[]);
        }
        Ok(())
    }

    /// Reads an object, like [`SegmentStore::get`].
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn get(&self, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
        self.shared.get(name)
    }

    #[must_use]
    pub fn contains(&self, name: Fingerprint) -> bool {
        self.shared.contains(name)
    }

    #[must_use]
    pub fn stats(&self) -> Stats {
        self.shared.stats()
    }
}

impl Drop for SegmentReader {
    fn drop(&mut self) {
        let _ = self.shared.marks.flush(&self.shared.state);
    }
}

impl fmt::Debug for SegmentReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SegmentReader").field("root", &self.shared.root).finish_non_exhaustive()
    }
}

/// What the writer and the readers of one handle have in common.
struct Shared {
    root: PathBuf,
    dir: PathBuf,
    state: RwLock<State>,
    marks: MarkLog,
}

impl Shared {
    fn new(root: &Path) -> io::Result<Self> {
        let dir = root.join("segments");
        let marks = root.join("marks");
        fs::create_dir_all(&dir)?;
        fs::create_dir_all(&marks)?;
        Ok(Self { root: root.to_owned(), dir, state: RwLock::default(), marks: MarkLog::new(marks) })
    }

    fn get(&self, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
        let found = {
            let state = read(&self.state);
            state.index.get(&name).and_then(|&location| {
                let segment = state.segments.get(&location.segment)?;
                Some((location, Arc::clone(&segment.file), segment.reads.clone()))
            })
        };
        let Some((location, file, reads)) = found else { return Ok(None) };
        let Some(bytes) = catalog::read_record(&file, location, name)? else {
            let mut state = write(&self.state);
            if state.index.get(&name) == Some(&location) {
                state.index.remove(&name);
            }
            return Ok(None);
        };
        if reads.is_some_and(|reads| reads.mark(location.ordinal)) && self.marks.count() {
            // Marks are hints: failing to write them must not fail the read.
            let _ = self.marks.flush(&self.state);
        }
        Ok(Some(bytes))
    }

    fn contains(&self, name: Fingerprint) -> bool {
        read(&self.state).index.contains_key(&name)
    }

    fn stats(&self) -> Stats {
        let state = read(&self.state);
        Stats {
            objects: state.index.len() as u64,
            segments: state.segments.len() as u64,
            bytes: state.bytes(),
        }
    }
}

/// The writer's side of the active segment, and the pins.
struct Writer {
    id: u64,
    /// Opened for appending; reads go through the segment's own handle.
    file: File,
    len: u64,
    /// Names and lengths of the records in the active segment, for its index file.
    records: Vec<(Fingerprint, u64)>,
    /// The active segment must be sealed before the next append: either a seal began and did
    /// not finish, so readers may already take the segment as complete, or a failed write
    /// left part of a record after `len`, which must stay behind the last record.
    sealing: bool,
    pins: HashSet<Fingerprint>,
    buffer: Vec<u8>,
}

impl Writer {
    /// Appends a record, sealing the active segment first if the record does not fit.
    /// Returns whether it sealed.
    fn append(
        &mut self,
        shared: &Shared,
        segment_size: u64,
        name: Fingerprint,
        payload: &[u8],
    ) -> io::Result<bool> {
        let len = payload.len() as u64;
        let full = self.len.saturating_add(RECORD_OVERHEAD + len) > segment_size
            || self.records.len() >= MAX_RECORDS;
        let seal = self.sealing || !self.records.is_empty() && full;
        if seal {
            self.seal(shared)?;
        }
        self.buffer.clear();
        format::encode_record(&mut self.buffer, name, payload);
        let written = disk::write(&mut self.file, &self.buffer);
        self.buffer.clear();
        self.buffer.shrink_to(BUFFER_KEEP);
        if let Err(error) = written {
            self.sealing = true;
            return Err(error);
        }
        let entry = Entry { name, offset: self.len, len };
        self.len += RECORD_OVERHEAD + len;
        self.records.push((name, len));
        write(&shared.state).add_records(self.id, &[entry]);
        Ok(seal)
    }

    fn seal(&mut self, shared: &Shared) -> io::Result<()> {
        self.sealing = true;
        disk::sync(&self.file)?;
        let index = format::encode_index(self.id, self.len, &self.records);
        disk::replace(&catalog::path(&shared.dir, self.id, INDEX), &index, true)?;
        let next = self.id + 1;
        let (file, reader) = create_segment(&shared.dir, next)?;
        {
            let mut state = write(&shared.state);
            if let Some(segment) = state.segments.get_mut(&self.id) {
                segment.seal(index.len() as u64);
            }
            state.segments.insert(next, Segment::new(reader));
        }
        self.id = next;
        self.file = file;
        self.len = SEGMENT_HEADER;
        self.records.clear();
        self.sealing = false;
        Ok(())
    }
}

/// Builds the catalog from the files and repairs what a crash can leave behind.
fn recover(shared: &Shared) -> io::Result<Writer> {
    let dir = &shared.dir;
    let ids = catalog::list(dir, SEGMENT)?;
    let (&active, sealed) = ids.split_last().unwrap_or((&1, &[]));
    // Index files of collected segments, and a stale one of the active segment left by a
    // seal that did not get as far as creating the next segment.
    for id in catalog::list(dir, INDEX)? {
        if id == active || ids.binary_search(&id).is_err() {
            disk::remove(&catalog::path(dir, id, INDEX))?;
        }
    }

    let mut state = State::default();
    for &id in sealed {
        let Some((file, file_len)) = catalog::open_segment(dir, id)? else {
            // A sealed segment without its header holds nothing that can be trusted.
            disk::remove(&catalog::path(dir, id, SEGMENT))?;
            disk::remove(&catalog::path(dir, id, INDEX))?;
            continue;
        };
        let mut loaded = catalog::load_sealed(dir, id, &file, file_len)?;
        if loaded.index_len == 0 {
            let records: Vec<_> = loaded.entries.iter().map(|entry| (entry.name, entry.len)).collect();
            let index = format::encode_index(id, loaded.len, &records);
            disk::replace(&catalog::path(dir, id, INDEX), &index, true)?;
            loaded.index_len = index.len() as u64;
        }
        state.segments.insert(id, Segment::new(file));
        state.add_records(id, &loaded.entries);
        if let Some(segment) = state.segments.get_mut(&id) {
            segment.seal(loaded.index_len);
        }
    }

    // Readers may already have read the newest segment, so it is never cut or rewritten. A
    // torn record at its end is sealed off behind the valid ones, and a segment without a
    // valid header holds nothing and is removed. Either way writing goes on in a new segment.
    let mut active = active;
    let mut torn = false;
    let (file, reader, entries) = if let Some((reader, file_len)) = catalog::open_segment(dir, active)? {
        let (entries, end) = catalog::scan(&reader, SEGMENT_HEADER, file_len)?;
        torn = end < file_len;
        (disk::open_append(&catalog::path(dir, active, SEGMENT))?, reader, entries)
    } else {
        if !ids.is_empty() {
            disk::remove(&catalog::path(dir, active, SEGMENT))?;
            active += 1;
        }
        let (file, reader) = create_segment(dir, active)?;
        (file, reader, Vec::new())
    };
    state.segments.insert(active, Segment::new(reader));
    state.add_records(active, &entries);
    let len = state.segments.get(&active).map_or(SEGMENT_HEADER, |segment| segment.len);
    *write(&shared.state) = state;
    let mut writer = Writer {
        id: active,
        file,
        len,
        records: entries.iter().map(|entry| (entry.name, entry.len)).collect(),
        sealing: false,
        pins: HashSet::new(),
        buffer: Vec::new(),
    };
    if torn {
        writer.seal(shared)?;
    }
    Ok(writer)
}

/// Creates segment `id` holding only its header, replacing any file of that name, and opens
/// it for appending and for reading.
fn create_segment(dir: &Path, id: u64) -> io::Result<(File, File)> {
    let path = catalog::path(dir, id, SEGMENT);
    disk::create(&path, &format::segment_header(id))?;
    Ok((disk::open_append(&path)?, File::open(&path)?))
}

fn lock_writer(root: &Path) -> io::Result<File> {
    let file = OpenOptions::new().write(true).create(true).truncate(false).open(root.join("lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(io::Error::new(
            ErrorKind::WouldBlock,
            format!("{} is open for writing elsewhere", root.display()),
        )),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn remove_temporary(dir: &Path) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        if path.extension().is_some_and(|ext| ext == "tmp") {
            disk::remove(&path)?;
        }
    }
    Ok(())
}

fn index_file_len(dir: &Path, id: u64) -> u64 {
    fs::metadata(catalog::path(dir, id, INDEX)).map_or(0, |meta| meta.len())
}

// Locks ignore poisoning. A panic while one is held can leave locations that no longer
// match the files, but since every read is verified, the result is a miss, not wrong data.

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}
