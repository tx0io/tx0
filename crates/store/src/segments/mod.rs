//! Objects packed into append-only segment files, written by any number of processes at once.
//!
//! Layout under the root:
//!
//! ```text
//! lock                          held while runs are merged or segments collected
//! segments/<id>.seg             records, appended in order
//! segments/<id>.ids             sidecar of an unsealed segment: its records' names and lengths
//! segments/<first>-<last>.idx   a run: sorted index over sealed segments
//! marks/<pid>-<n>               read marks of one process
//! ```
//!
//! Segment ids are 16 hex digits. Each writing process appends to a segment of its own: it
//! claims a new id by creating the sidecar exclusively and holds a lock on the sidecar for as
//! long as it writes. When a process ends, the operating system releases the lock, and the
//! next process that writes takes the segment over. So a CLI, a hook, an editor's language
//! server and a coding agent's tools all read and write the same store at once, and none of
//! them ever runs without it.
//!
//! When a segment is full, its writer syncs it, writes a run listing it, and removes its
//! sidecar. Runs are sorted by name and looked up in place through a memory map (see `run`),
//! so opening a store reads no index and costs the same at any size; a reader holds in memory
//! only the sidecars of the few unsealed segments. Sealing merges runs of similar size under
//! the store lock, which keeps their number near the logarithm of the store's size, and
//! collects old segments when the store exceeds its budget.
//!
//! Appends are buffered and reach the file when the buffer fills, on [`SegmentStore::sync`]
//! and when the handle is dropped. Nothing is synced to the disk then: every record carries a
//! checksum, so a record lost or torn by a power failure is a miss, never wrong bytes. Only
//! sealing, which publishes a run, and collection, which deletes what it did not copy, sync.
//!
//! A crash leaves at worst a torn record at the end of a segment, a sidecar that lists less
//! than its segment holds, a segment without its run, or files of a merge or collection that
//! did not finish. Each is detected: a torn record fails its checksum, a segment whose
//! sidecar and length disagree is sealed by scanning it, a sealed segment without a run is
//! scanned and given one, and a run is only used for the segments that exist. Nothing a
//! reader may have read is overwritten, and segment ids are never reused. A collection copies
//! what it keeps and syncs the copies before it deletes the source, so an object it keeps
//! survives a crash at any step.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, SystemTime};

use tx0_fingerprint::Fingerprint;

mod catalog;
mod disk;
mod format;
mod marks;
mod run;
#[cfg(test)]
mod tests;

use catalog::{Active, Catalog, Entry, Files, Location, MAX_RECORDS, SEGMENT, SIDECAR};
use disk::At;
use format::{RECORD_OVERHEAD, SEGMENT_HEADER};
use marks::MarkLog;
use run::{Listed, Row, Run, RunWriter};

/// Appends are written out once this much is buffered.
const BUFFER: usize = 256 << 10;
/// A read buffer of a thread keeps at most this much memory between reads.
const READ_BUFFER_KEEP: usize = 1 << 20;
/// Segments never grow beyond this, so offsets fit in the 32 bits a run gives them.
const MAX_SEGMENT: u64 = 1 << 31;
/// The largest object: its length fits in 32 bits with the record around it.
const MAX_OBJECT: usize = u32::MAX as usize - format::RECORD_HEADER - 16;
/// Temporary files older than this are left over from a crash.
const STALE_TEMPORARY: Duration = Duration::from_secs(3600);
/// A sidecar without a segment older than this belongs to a claim that died.
const STALE_CLAIM: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// A segment is sealed when the next record would grow it beyond this size. A record
    /// larger than this gets a segment of its own. At most 2 GiB.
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
    /// Bytes of segments and runs.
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

/// A handle that reads and writes the store. Any number of handles, in this process or
/// others, may be open at once.
///
/// All methods take `&self` and may be called from many threads. Appends, seals, pins and
/// collections of one handle are serialized among themselves; reads run in parallel with all
/// of them.
pub struct SegmentStore {
    view: View,
    writer: Mutex<Option<Writer>>,
    pins: Mutex<HashSet<Fingerprint>>,
    /// The segment this handle writes, and how much of it is in the file; the rest is in the
    /// writer's buffer.
    own: AtomicU64,
    flushed: AtomicU64,
    /// Whether this handle looked for what crashes left; once is enough.
    tidied: AtomicBool,
    /// Why the store could not be written, once it could not: a store on a read-only file
    /// system, or of another user, is not tried again for every object.
    refused: Mutex<Option<ErrorKind>>,
    config: Config,
}

/// The domain of object names.
const OBJECT_DOMAIN: &str = "tx0 store object v1";

impl SegmentStore {
    /// The name an object with these bytes has.
    #[must_use]
    pub fn name_of(bytes: &[u8]) -> Fingerprint {
        Fingerprint::of_bytes(OBJECT_DOMAIN, bytes)
    }

    /// Opens the store at `root`. This reads the list of files and the sidecars of unsealed
    /// segments, and nothing else: no index is loaded, and no directory or file is created
    /// until something is stored.
    ///
    /// # Errors
    ///
    /// On file system errors other than a missing store.
    pub fn open(root: &Path, config: Config) -> io::Result<Self> {
        let view = View::new(root);
        view.refresh()?;
        let config =
            Config { segment_size: config.segment_size.clamp(SEGMENT_HEADER + 1, MAX_SEGMENT), ..config };
        Ok(Self {
            view,
            writer: Mutex::new(None),
            pins: Mutex::new(HashSet::new()),
            own: AtomicU64::new(0),
            flushed: AtomicU64::new(0),
            tidied: AtomicBool::new(false),
            refused: Mutex::new(None),
            config,
        })
    }

    /// Stores bytes under [`SegmentStore::name_of`] and returns that name.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn put(&self, bytes: &[u8]) -> io::Result<Fingerprint> {
        let name = Self::name_of(bytes);
        self.insert(name, bytes)?;
        Ok(name)
    }

    /// Stores bytes under a name of the caller's choosing. A name stands for one object for
    /// as long as the object is present: if `name` is present, this does nothing.
    ///
    /// # Errors
    ///
    /// On file system errors, including those of a collection that sealing started, and for
    /// objects of 4 GiB or more.
    pub fn insert(&self, name: Fingerprint, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() > MAX_OBJECT {
            return Err(io::Error::new(ErrorKind::InvalidInput, "objects must be smaller than 4 GiB"));
        }
        if self.contains(name) {
            return Ok(());
        }
        let mut guard = lock(&self.writer);
        if self.contains(name) {
            return Ok(());
        }
        let writer = self.writer(&mut guard)?;
        let sealed = writer.append(self, name, bytes)?;
        if sealed {
            self.maintain(writer, false)?;
        }
        Ok(())
    }

    /// The writer, taking over a segment that no process writes any more, or claiming a new
    /// one.
    fn writer<'w>(&self, guard: &'w mut Option<Writer>) -> io::Result<&'w mut Writer> {
        if guard.is_none() {
            if let Some(kind) = *lock(&self.refused) {
                return Err(kind.into());
            }
            let made = fs::create_dir_all(&self.view.dir).and_then(|()| match Writer::adopt(self)? {
                Some(writer) => Ok(writer),
                None => Writer::claim(self),
            });
            let writer = made.inspect_err(|error| {
                if matches!(error.kind(), ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem) {
                    *lock(&self.refused) = Some(error.kind());
                }
            })?;
            *guard = Some(writer);
        }
        Ok(guard.as_mut().expect("just made"))
    }

    /// Reads an object. Returns `None` if it is not present, or if its record is damaged, in
    /// which case it is forgotten so that it can be stored again.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn get(&self, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
        self.get_with(name, <[u8]>::to_vec)
    }

    /// Reads an object and hands its bytes to `f`, without copying them into a buffer of
    /// their own.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn get_with<R>(&self, name: Fingerprint, f: impl FnOnce(&[u8]) -> R) -> io::Result<Option<R>> {
        self.view.get_with(name, f, |location, buf| self.read_buffered(location, name, buf))
    }

    /// Reads a record that may still be in the writer's buffer. `None` if it is not.
    fn read_buffered(&self, location: Location, name: Fingerprint, buf: &mut Vec<u8>) -> Option<Record> {
        let end = location.offset + RECORD_OVERHEAD + location.len;
        if location.segment != self.own.load(Ordering::Acquire) || end <= self.flushed.load(Ordering::Acquire)
        {
            return None;
        }
        let guard = lock(&self.writer);
        let writer = guard.as_ref().filter(|w| w.id == location.segment && location.offset >= w.flushed)?;
        let start = usize::try_from(location.offset - writer.flushed).ok()?;
        let size = usize::try_from(RECORD_OVERHEAD + location.len).ok()?;
        buf.clear();
        buf.extend_from_slice(writer.buffer.get(start..start + size)?);
        Some(format::record_payload(buf, name).map_or(Record::Damaged, Record::Valid))
    }

    #[must_use]
    pub fn contains(&self, name: Fingerprint) -> bool {
        read(&self.view.catalog).contains(&name)
    }

    /// Protects `name` from collection by this handle until it is unpinned, whether or not it
    /// is present now. Returns whether it is present; if so, it stays present as long as no
    /// other handle collects. Pins live in memory and end with the handle.
    pub fn pin(&self, name: Fingerprint) -> bool {
        lock(&self.pins).insert(name);
        self.contains(name)
    }

    pub fn unpin(&self, name: Fingerprint) {
        lock(&self.pins).remove(&name);
    }

    /// Deletes sealed segments, oldest first, until the store takes at most `budget` bytes.
    /// Objects of a deleted segment that were read since it was sealed, or that are pinned,
    /// are first copied into this handle's segment.
    ///
    /// If that is not enough, because so much was read, the segments that hold those copies
    /// are collected as well, this time keeping only pinned objects. The store then exceeds
    /// the budget only by its unsealed segments and what is pinned.
    ///
    /// Waits while another handle merges runs or collects.
    ///
    /// # Errors
    ///
    /// On file system errors. Objects that are kept survive an error or a crash at any step.
    pub fn collect(&self, budget: u64) -> io::Result<Collected> {
        let mut guard = lock(&self.writer);
        let writer = self.writer(&mut guard)?;
        writer.flush(self)?;
        let _lock = self.view.lock_maintenance(true)?;
        self.view.refresh()?;
        let collected = self.collect_locked(writer, budget)?;
        self.view.merge_runs()?;
        Ok(collected)
    }

    /// Merges runs, repairs what crashes left, and collects if the store exceeds its budget,
    /// unless another handle is doing so.
    fn maintain(&self, writer: &mut Writer, wait: bool) -> io::Result<Collected> {
        let Some(_lock) = self.view.lock_maintenance(wait)? else { return Ok(Collected::default()) };
        self.view.refresh()?;
        if !self.tidied.swap(true, Ordering::Relaxed) {
            self.view.tidy()?;
        }
        self.view.merge_runs()?;
        if read(&self.view.catalog).bytes() > self.config.budget {
            let collected = self.collect_locked(writer, self.config.budget)?;
            self.view.merge_runs()?;
            return Ok(collected);
        }
        Ok(Collected::default())
    }

    /// Checks every run, rebuilds damaged ones from their segments, and does what sealing
    /// does under the store lock. Waits for other handles that do so.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn verify(&self) -> io::Result<Collected> {
        let mut guard = lock(&self.writer);
        let writer = self.writer(&mut guard)?;
        {
            let Some(_lock) = self.view.lock_maintenance(true)? else { unreachable!("waited for the lock") };
            self.view.refresh()?;
            let damaged: Vec<String> = read(&self.view.catalog)
                .runs
                .iter()
                .filter(|r| !r.run.verify())
                .map(|r| r.name.clone())
                .collect();
            for name in damaged {
                disk::remove(&self.view.dir.join(name))?;
            }
        }
        self.tidied.store(false, Ordering::Relaxed);
        self.maintain(writer, true)
    }

    fn collect_locked(&self, writer: &mut Writer, budget: u64) -> io::Result<Collected> {
        let view = &self.view;
        view.marks.consolidate(&view.catalog)?;
        let mut collected = Collected::default();
        let mut listed = HashMap::new();
        let (before, mut wanted) = {
            let catalog = read(&view.catalog);
            // The segments that are expected to go, oldest first, if nothing were kept. Their
            // records are read from their runs in one pass.
            let mut excess = catalog.bytes().saturating_sub(budget);
            let wanted: HashSet<u64> = catalog
                .sealed
                .iter()
                .take_while(|(_, row)| {
                    let take = excess > 0;
                    excess = excess.saturating_sub(row.len);
                    take
                })
                .map(|(id, _)| *id)
                .collect();
            (catalog.sealed.keys().copied().collect::<BTreeSet<u64>>(), wanted)
        };
        writer.sealed.clear();
        // The first round takes the segments sealed before it began. The second also takes
        // the segments this handle sealed in the first round, which hold what it kept;
        // segments it seals in the second hold nothing but pinned copies.
        for keep_read in [true, false] {
            // The copies of the first round that did not fill a segment are still in the
            // segment this handle writes. Sealing it lets the second round take them too;
            // otherwise the second round's pinned copies would seal them, unpinned, into a
            // segment it does not take.
            if !keep_read
                && !writer.sealed.is_empty()
                && !writer.records.is_empty()
                && read(&view.catalog).bytes() > budget
            {
                writer.seal(self)?;
            }
            let mine: BTreeSet<u64> =
                if keep_read { BTreeSet::new() } else { writer.sealed.iter().copied().collect() };
            loop {
                let (oldest, bytes) = {
                    let catalog = read(&view.catalog);
                    let oldest =
                        catalog.sealed.keys().copied().find(|id| before.contains(id) || mine.contains(id));
                    (oldest, catalog.bytes())
                };
                let Some(id) = oldest else { break };
                if bytes <= budget {
                    return Ok(collected);
                }
                wanted.insert(id);
                self.collect_segment(writer, id, keep_read, &mut collected, &mut listed, &wanted)?;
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
        listed: &mut HashMap<u64, Vec<Listed>>,
        wanted: &HashSet<u64>,
    ) -> io::Result<()> {
        let view = &self.view;
        let mut entries = if let Some(entries) = listed.remove(&id) {
            entries
        } else if let Some(run) = read(&view.catalog).run_of(id).cloned() {
            // Reading a run once gives the records of all its segments that are collected.
            let fill: HashSet<u64> =
                run.ids().filter(|s| wanted.contains(s) && !listed.contains_key(s)).collect();
            for entry in run.iter().filter(|e| fill.contains(&e.segment)) {
                listed.entry(entry.segment).or_default().push(entry);
            }
            listed.remove(&id).unwrap_or_default()
        } else {
            view.scan_sealed(id)?
        };
        entries.sort_unstable_by_key(|e| e.ordinal);
        let reads = read(&view.catalog).reads.get(&id).cloned();
        let file = view.files.get(&view.dir, id)?;
        let pins = lock(&self.pins).clone();
        for entry in entries {
            let location = Location::from(entry);
            // Only the current copy counts: older ones are left by collections that a crash
            // interrupted, or by two processes storing the same object.
            let current =
                read(&view.catalog).locate(&entry.name).into_iter().max_by_key(|l| (l.segment, l.offset));
            if current != Some(location) {
                continue;
            }
            let keep = pins.contains(&entry.name)
                || keep_read && reads.as_ref().is_some_and(|reads| reads.is_marked(entry.ordinal));
            let payload = match &file {
                Some(file) if keep => catalog::read_record(file, location, entry.name)?,
                _ => None,
            };
            if let Some(payload) = payload {
                writer.append(self, entry.name, &payload)?;
                collected.kept += 1;
            } else {
                collected.dropped += 1;
            }
        }
        writer.flush(self)?;
        disk::sync(&writer.segment).at(&catalog::segment_path(&view.dir, writer.id, SEGMENT))?;
        disk::remove(&catalog::segment_path(&view.dir, id, SEGMENT))?;
        view.files.forget(id);
        let empty: Vec<String> = {
            let mut catalog = write(&view.catalog);
            catalog.sealed.remove(&id);
            catalog.reads.remove(&id);
            let sealed = &catalog.sealed;
            catalog
                .runs
                .iter()
                .filter(|r| r.run.ids().all(|id| !sealed.contains_key(&id)))
                .map(|r| r.name.clone())
                .collect()
        };
        for name in empty {
            disk::remove(&view.dir.join(&name))?;
            write(&view.catalog).runs.retain(|r| r.name != name);
        }
        collected.segments += 1;
        Ok(())
    }

    /// Writes buffered objects to the file and read marks to their file. This makes objects
    /// visible to other processes and safe from a crash of this one; a power failure may
    /// still lose them, which costs a miss, not a wrong answer.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn sync(&self) -> io::Result<()> {
        if let Some(writer) = lock(&self.writer).as_mut() {
            writer.flush(self)?;
        }
        self.view.marks.flush(&self.view.catalog)
    }

    /// Catches up with what other handles wrote since this one was opened.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn refresh(&self) -> io::Result<()> {
        self.view.refresh()
    }

    #[must_use]
    pub fn stats(&self) -> Stats {
        self.view.stats()
    }
}

impl Drop for SegmentStore {
    fn drop(&mut self) {
        // Errors cannot be reported here; `sync` is the way to see them.
        if let Some(mut writer) = lock(&self.writer).take() {
            let _ = writer.flush(self);
            // Every handle opened later reads the sidecar of an unsealed segment into memory,
            // so one that holds many records is sealed now, and only its run, which is looked
            // up in place, is read from then on.
            if writer.records.len() >= SEAL_ON_CLOSE && !writer.sealing && writer.seal_last(self).is_ok() {
                let _ = self.view.merge_runs_if_free();
            }
        }
        let _ = self.view.marks.flush(&self.view.catalog);
    }
}

/// A handle that ends with at least this many records in its unsealed segment seals it.
const SEAL_ON_CLOSE: usize = 4096;

impl fmt::Debug for SegmentStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SegmentStore")
            .field("root", &self.view.root)
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

/// A read-only view of a store that other handles may be writing. It writes nothing but its
/// read marks, and works on stores it cannot write, or that do not exist.
///
/// A reader sees the objects that were present when it was opened or last refreshed, minus
/// those that turn out to be damaged.
pub struct SegmentReader {
    view: View,
}

impl SegmentReader {
    /// # Errors
    ///
    /// On file system errors other than a missing store.
    pub fn open(root: &Path) -> io::Result<Self> {
        let view = View::new(root);
        view.refresh()?;
        Ok(Self { view })
    }

    /// Catches up with the writers: reads records appended since the last refresh, finds new
    /// runs and segments and forgets collected ones.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn refresh(&self) -> io::Result<()> {
        self.view.refresh()
    }

    /// Reads an object, like [`SegmentStore::get`].
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn get(&self, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
        self.get_with(name, <[u8]>::to_vec)
    }

    /// Reads an object, like [`SegmentStore::get_with`].
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn get_with<R>(&self, name: Fingerprint, f: impl FnOnce(&[u8]) -> R) -> io::Result<Option<R>> {
        self.view.get_with(name, f, |_, _| None)
    }

    #[must_use]
    pub fn contains(&self, name: Fingerprint) -> bool {
        read(&self.view.catalog).contains(&name)
    }

    /// Hands every object to `f` once, with its bytes, and returns how many there were. The
    /// segments are read front to back in the order they were written, so this costs one
    /// sequential read of the store. Damaged records are left out, and reading this way
    /// leaves no read marks: it does not keep objects from being collected.
    ///
    /// # Errors
    ///
    /// On file system errors, and those of `f`, which end the walk.
    pub fn for_each(&self, f: impl FnMut(Fingerprint, &[u8]) -> io::Result<()>) -> io::Result<u64> {
        self.view.for_each(f)
    }

    #[must_use]
    pub fn stats(&self) -> Stats {
        self.view.stats()
    }
}

impl Drop for SegmentReader {
    fn drop(&mut self) {
        let _ = self.view.marks.flush(&self.view.catalog);
    }
}

impl fmt::Debug for SegmentReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SegmentReader").field("root", &self.view.root).finish_non_exhaustive()
    }
}

/// What reading a record found.
enum Record {
    /// The record is whole; its payload lies at this range of the buffer.
    Valid(std::ops::Range<usize>),
    /// The bytes are not the record they should be.
    Damaged,
    /// Its segment was collected meanwhile.
    Gone,
}

thread_local! {
    static READ_BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// What readers and writers of one handle share.
struct View {
    root: PathBuf,
    dir: PathBuf,
    catalog: RwLock<Catalog>,
    files: Files,
    marks: MarkLog,
    refreshing: Mutex<()>,
}

impl View {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            dir: root.join("segments"),
            catalog: RwLock::default(),
            files: Files::default(),
            marks: MarkLog::new(root.join("marks")),
            refreshing: Mutex::new(()),
        }
    }

    fn refresh(&self) -> io::Result<()> {
        let _refreshing = lock(&self.refreshing);
        // This lists one directory and reads the sidecars' new entries, so readers wait for
        // it only briefly.
        write(&self.catalog).refresh(&self.dir).map(drop)
    }

    fn get_with<R>(
        &self,
        name: Fingerprint,
        f: impl FnOnce(&[u8]) -> R,
        buffered: impl Fn(Location, &mut Vec<u8>) -> Option<Record>,
    ) -> io::Result<Option<R>> {
        let mut candidates = read(&self.catalog).locate(&name);
        if candidates.is_empty() {
            return Ok(None);
        }
        let mut buf = READ_BUFFER.with(RefCell::take);
        let mut found = None;
        let mut result = Ok(());
        let mut tried = Vec::new();
        let mut f = Some(f);
        // A collection may delete a segment between finding a copy and reading it, after
        // copying what it keeps; the copies are then found by looking again. The new copy
        // may be collected too before it is read, so this goes on for as long as looking
        // again finds copies not tried yet. Each round means a segment was deleted, so it
        // ends when collections do.
        loop {
            let mut gone = false;
            let todo: Vec<Location> = candidates.iter().copied().filter(|l| !tried.contains(l)).collect();
            if todo.is_empty() {
                break;
            }
            for location in todo {
                tried.push(location);
                let payload = match buffered(location, &mut buf) {
                    Some(payload) => payload,
                    None => match self.read_into(location, name, &mut buf) {
                        Ok(payload) => payload,
                        Err(error) => {
                            result = Err(error);
                            break;
                        }
                    },
                };
                match payload {
                    Record::Valid(range) => {
                        self.mark(location);
                        found = f.take().map(|f| f(&buf[range]));
                        break;
                    }
                    Record::Damaged => {
                        write(&self.catalog).bad.insert((location.segment, location.offset));
                    }
                    Record::Gone => gone = true,
                }
            }
            if found.is_some() || result.is_err() || !gone {
                break;
            }
            candidates = read(&self.catalog).locate(&name);
        }
        if buf.capacity() > READ_BUFFER_KEEP {
            buf = Vec::new();
        }
        READ_BUFFER.with(|b| *b.borrow_mut() = buf);
        result.map(|()| found)
    }

    /// Reads and verifies a record.
    fn read_into(&self, location: Location, name: Fingerprint, buf: &mut Vec<u8>) -> io::Result<Record> {
        let active = read(&self.catalog).active.get(&location.segment).map(|a| Arc::clone(&a.file));
        let file = match active {
            Some(file) => file,
            None => match self.files.get(&self.dir, location.segment)? {
                Some(file) => file,
                None => return Ok(Record::Gone),
            },
        };
        Ok(catalog::read_record_into(&file, location, name, buf)?.map_or(Record::Damaged, Record::Valid))
    }

    fn mark(&self, location: Location) {
        let reads = {
            let catalog = read(&self.catalog);
            if !catalog.sealed.contains_key(&location.segment) {
                return;
            }
            catalog.reads.get(&location.segment).cloned()
        };
        let reads = reads.or_else(|| write(&self.catalog).read_set(location.segment));
        if reads.is_some_and(|reads| reads.mark(location.ordinal)) && self.marks.count() {
            // Marks are hints: failing to write them must not fail the read.
            let _ = self.marks.flush(&self.catalog);
        }
    }

    fn stats(&self) -> Stats {
        let catalog = read(&self.catalog);
        // Every run is sorted, so the distinct names of all of them are counted by merging.
        let mut active: Vec<Fingerprint> = catalog
            .active
            .values()
            .flat_map(|a| a.entries.iter())
            .filter(|(_, l)| !catalog.bad.contains(&(l.segment, l.offset)))
            .map(|(name, _)| *name)
            .collect();
        active.sort_unstable();
        let live = |l: &Listed| {
            catalog.sealed.contains_key(&l.segment) && !catalog.bad.contains(&(l.segment, l.offset))
        };
        let mut sources: Vec<Box<dyn Iterator<Item = Fingerprint> + '_>> = catalog
            .runs
            .iter()
            .map(|r| {
                Box::new(r.run.iter().filter(live).map(|l| l.name))
                    as Box<dyn Iterator<Item = Fingerprint> + '_>
            })
            .collect();
        sources.push(Box::new(active.into_iter()));
        let mut objects = 0;
        let mut last = None;
        merge_sorted(sources, Ord::cmp, |name| {
            if last != Some(name) {
                objects += 1;
                last = Some(name);
            }
            Ok(())
        })
        .expect("counting does not fail");
        Stats {
            objects,
            segments: (catalog.sealed.len() + catalog.active.len()) as u64,
            bytes: catalog.bytes(),
        }
    }

    /// See [`SegmentReader::for_each`]. Of several copies of an object, only the current
    /// one counts, as in a collection.
    fn for_each(&self, mut f: impl FnMut(Fingerprint, &[u8]) -> io::Result<()>) -> io::Result<u64> {
        let segments: Vec<(u64, u64, Option<Arc<File>>)> = {
            let catalog = read(&self.catalog);
            let sealed = catalog.sealed.values().map(|row| (row.id, row.len, None));
            let active = catalog.active.iter().map(|(id, a)| (*id, a.end, Some(Arc::clone(&a.file))));
            sealed.chain(active).collect()
        };
        let mut count = 0;
        for (id, end, file) in segments {
            let file = match file {
                Some(file) => file,
                None => match self.files.get(&self.dir, id)? {
                    Some(file) => file,
                    None => continue,
                },
            };
            catalog::scan_payloads(&file, SEGMENT_HEADER, end, |entry, payload| {
                let current =
                    read(&self.catalog).locate(&entry.name).into_iter().max_by_key(|l| (l.segment, l.offset));
                if current.is_some_and(|l| l.segment == id && l.offset == entry.offset) {
                    count += 1;
                    f(entry.name, payload)?;
                }
                Ok(())
            })?;
        }
        Ok(count)
    }

    /// Takes the store lock, waiting for it or not.
    fn lock_maintenance(&self, wait: bool) -> io::Result<Option<File>> {
        let path = self.root.join("lock");
        let file = OpenOptions::new().write(true).create(true).truncate(false).open(&path).at(&path)?;
        if wait {
            tx0_sys::lock::lock(&file).at(&path)?;
            return Ok(Some(file));
        }
        Ok(tx0_sys::lock::try_lock(&file).at(&path)?.then_some(file))
    }

    /// Merges runs as sealing does, if no other handle holds the store lock.
    fn merge_runs_if_free(&self) -> io::Result<()> {
        let Some(_lock) = self.lock_maintenance(false)? else { return Ok(()) };
        self.refresh()?;
        self.merge_runs()
    }

    /// Moves a segment that was just sealed from the unsealed segments to the sealed ones, with
    /// its run, in one step, so that no read misses its objects in between.
    fn publish_sealed(&self, row: Row) -> io::Result<()> {
        let path = catalog::run_path(&self.dir, row.id, row.id);
        let file = match File::open(&path) {
            Ok(file) => file,
            // A merge took the run in already.
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let mut catalog = write(&self.catalog);
                catalog.active.remove(&row.id);
                return catalog.refresh(&self.dir).map(drop);
            }
            Err(error) => return Err(error).at(&path),
        };
        let run =
            Run::open(&file).at(&path)?.ok_or_else(|| io::Error::other("a run just written is not a run"))?;
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        let mut catalog = write(&self.catalog);
        catalog.active.remove(&row.id);
        catalog.sealed.insert(row.id, row);
        catalog.runs.insert(0, catalog::RunFile { name, run: Arc::new(run) });
        Ok(())
    }

    /// The records of sealed segment `id`, by scanning it.
    fn scan_sealed(&self, id: u64) -> io::Result<Vec<Listed>> {
        let Some((file, len)) = catalog::open_segment(&self.dir, id)? else { return Ok(Vec::new()) };
        let (entries, _) = catalog::scan(&file, SEGMENT_HEADER, len)?;
        Ok(listed(id, &entries))
    }

    /// Under the store lock: removes what crashes and older layouts left, and gives sealed
    /// segments without a run one, by scanning them.
    fn tidy(&self) -> io::Result<()> {
        let listing = catalog::list(&self.dir)?;
        let now = SystemTime::now();
        for path in &listing.other {
            let stale = path.extension().is_some_and(|e| e == "tmp")
                && fs::metadata(path)
                    .and_then(|m| m.modified())
                    .is_ok_and(|t| now.duration_since(t).unwrap_or_default() > STALE_TEMPORARY);
            if stale || path.extension().is_some_and(|e| e == catalog::RUN) {
                disk::remove(path)?;
            }
        }
        let (sealed, active, used): (BTreeSet<u64>, BTreeSet<u64>, BTreeSet<String>) = {
            let catalog = read(&self.catalog);
            (
                catalog.sealed.keys().copied().collect(),
                catalog.active.keys().copied().collect(),
                catalog.runs.iter().map(|r| r.name.clone()).collect(),
            )
        };
        // Runs not in use are damaged, or were merged into another and outlived a crash. A run
        // sealed by another process since the last refresh is neither.
        let segments: BTreeSet<u64> = listing.segments.iter().copied().collect();
        for name in listing.runs.iter().filter(|name| !used.contains(*name)) {
            let path = self.dir.join(name);
            let Ok(file) = File::open(&path) else { continue };
            let replaced = |run: Run| run.ids().all(|id| sealed.contains(&id) || !segments.contains(&id));
            if Run::open(&file)?.filter(|run| catalog::named_by(run, name)).is_none_or(replaced) {
                disk::remove(&path)?;
            }
        }
        let old = |path: &Path| {
            fs::metadata(path)
                .and_then(|m| m.modified())
                .is_ok_and(|t| now.duration_since(t).unwrap_or_default() > STALE_CLAIM)
        };
        for &id in &listing.sidecars {
            let sidecar = catalog::segment_path(&self.dir, id, SIDECAR);
            let segment = catalog::segment_path(&self.dir, id, SEGMENT);
            // A sidecar of a sealed segment, whose seal did not get as far as removing it; or
            // of a claim that died before its segment had a header. A claim takes a moment
            // between creating and locking its sidecar, so only old ones count.
            let leftover = sealed.contains(&id) || !active.contains(&id) && old(&sidecar);
            if leftover && let Some(_held) = try_lock_sidecar(&self.dir, id)? {
                if !sealed.contains(&id) && segments.contains(&id) {
                    disk::remove(&segment)?;
                }
                disk::remove(&sidecar)?;
            }
        }
        let sidecars: BTreeSet<u64> = listing.sidecars.iter().copied().collect();
        for &id in &listing.segments {
            if sealed.contains(&id) || sidecars.contains(&id) {
                continue;
            }
            // Neither listed in a run nor written by anyone: give it a run.
            match catalog::open_segment(&self.dir, id)? {
                Some((file, len)) => {
                    let (entries, end) = catalog::scan(&file, SEGMENT_HEADER, len)?;
                    write_run_of(&self.dir, id, end, &entries)?;
                }
                None => disk::remove(&catalog::segment_path(&self.dir, id, SEGMENT))?,
            }
        }
        self.refresh()
    }

    /// Under the store lock: merges runs of similar size, and rewrites runs that list mostly
    /// collected segments, until neither applies.
    fn merge_runs(&self) -> io::Result<()> {
        loop {
            let (runs, sealed) = {
                let catalog = read(&self.catalog);
                let mut runs: Vec<(String, Arc<Run>)> =
                    catalog.runs.iter().map(|r| (r.name.clone(), Arc::clone(&r.run))).collect();
                runs.sort_by_key(|(_, run)| run.rows.first().map_or(0, |row| row.id));
                (runs, catalog.sealed.clone())
            };
            let live = |run: &Run| {
                run.rows
                    .iter()
                    .filter(|r| sealed.contains_key(&r.id))
                    .map(|r| u64::from(r.records))
                    .sum::<u64>()
            };
            let sparse = runs.iter().position(|(_, run)| live(run) * 2 < run.len() as u64);
            let pick = if let Some(i) = sparse {
                vec![i]
            } else if runs.len() >= 2 && live(&runs[runs.len() - 1].1) * 2 >= live(&runs[runs.len() - 2].1) {
                // The newest two, and whatever else lies within the range they span.
                let first = runs[runs.len() - 2].1.rows.first().map_or(0, |r| r.id);
                (0..runs.len())
                    .filter(|&i| i >= runs.len() - 2 || runs[i].1.rows.last().is_some_and(|r| r.id >= first))
                    .collect()
            } else {
                return Ok(());
            };
            let inputs: Vec<(String, Arc<Run>)> = pick.into_iter().map(|i| runs[i].clone()).collect();
            self.merge(&inputs, &sealed)?;
            self.refresh()?;
            // A merge that left the runs as they were would only be repeated, forever.
            let unchanged = {
                let catalog = read(&self.catalog);
                catalog.runs.len() == runs.len()
                    && catalog
                        .runs
                        .iter()
                        .all(|r| runs.iter().any(|(name, run)| *name == r.name && Arc::ptr_eq(run, &r.run)))
            };
            if unchanged {
                return Ok(());
            }
        }
    }

    /// Writes one run that lists the live segments of `inputs`, then removes the inputs.
    /// Inputs that fail their checksum are rebuilt by scanning their segments.
    fn merge(&self, inputs: &[(String, Arc<Run>)], sealed: &BTreeMap<u64, Row>) -> io::Result<()> {
        let mut rows: Vec<Row> = Vec::new();
        let mut rebuilt: Vec<Vec<Listed>> = Vec::new();
        let mut verified: Vec<&Run> = Vec::new();
        for (_, run) in inputs {
            let live: Vec<Row> = run.rows.iter().filter(|r| sealed.contains_key(&r.id)).copied().collect();
            if run.verify() {
                verified.push(run);
                rows.extend(live);
            } else {
                let mut entries = Vec::new();
                for row in live {
                    // Readers find the records of a segment whose header is damaged through
                    // its run, so the rebuilt run lists them as well. Leaving the segment out
                    // while it exists would also keep the damaged run in use, and merge it
                    // again and again.
                    let Some((file, len)) = catalog::open_sealed(&self.dir, row.id)? else { continue };
                    // What a scan finds, which stops at the first damaged record, and what the
                    // damaged run lists after that and still verifies.
                    let (found, end) = catalog::scan(&file, SEGMENT_HEADER, len)?;
                    let mut by_offset: BTreeMap<u64, Listed> =
                        listed(row.id, &found).into_iter().map(|l| (l.offset, l)).collect();
                    for entry in run.iter().filter(|e| e.segment == row.id && e.offset >= end) {
                        if !by_offset.contains_key(&entry.offset)
                            && catalog::read_record(&file, Location::from(entry), entry.name)?.is_some()
                        {
                            by_offset.insert(entry.offset, entry);
                        }
                    }
                    let end =
                        by_offset.values().map(|l| l.offset + RECORD_OVERHEAD + l.len).max().unwrap_or(end);
                    let records = by_offset.values().map(|l| l.ordinal + 1).max().unwrap_or(0);
                    rows.push(Row { id: row.id, len: end, records });
                    entries.extend(by_offset.into_values());
                }
                entries.sort_unstable_by(run::order);
                rebuilt.push(entries);
            }
        }
        rows.sort_unstable_by_key(|r| r.id);
        rows.dedup_by_key(|r| r.id);
        let is_live = |l: &Listed| rows.binary_search_by_key(&l.segment, |r| r.id).is_ok();
        let count = verified.iter().map(|run| run.iter().filter(is_live).count()).sum::<usize>()
            + rebuilt.iter().map(Vec::len).sum::<usize>();
        let target = match (rows.first(), rows.last()) {
            (Some(first), Some(last)) => {
                let path = catalog::run_path(&self.dir, first.id, last.id);
                let (temp, file) = disk::temporary(&path)?;
                let mut writer =
                    RunWriter::new(BufWriter::with_capacity(1 << 20, file), rows.clone(), count as u64)?;
                let mut sources: Vec<Box<dyn Iterator<Item = Listed> + '_>> = verified
                    .iter()
                    .map(|run| Box::new(run.iter().filter(is_live)) as Box<dyn Iterator<Item = Listed> + '_>)
                    .collect();
                sources.extend(
                    rebuilt
                        .into_iter()
                        .map(|v| Box::new(v.into_iter()) as Box<dyn Iterator<Item = Listed> + '_>),
                );
                merge_sorted(sources, run::order, |entry| writer.push(&entry))?;
                let file = writer.finish()?.into_inner().map_err(io::IntoInnerError::into_error)?;
                disk::commit(&temp, &file, &path)?;
                Some(path)
            }
            _ => None,
        };
        for (name, run) in inputs {
            let path = self.dir.join(name);
            if Some(&path) != target.as_ref() {
                run.release();
                disk::remove(&path)?;
            }
        }
        Ok(())
    }
}

/// Feeds the items of sorted `sources` to `f` in order.
fn merge_sorted<'a, T: Copy>(
    mut sources: Vec<Box<dyn Iterator<Item = T> + 'a>>,
    cmp: impl Fn(&T, &T) -> std::cmp::Ordering,
    mut f: impl FnMut(T) -> io::Result<()>,
) -> io::Result<()> {
    let mut heads: Vec<Option<T>> = sources.iter_mut().map(Iterator::next).collect();
    loop {
        let mut best: Option<usize> = None;
        for (i, head) in heads.iter().enumerate() {
            if let Some(item) = head
                && best.is_none_or(|b| cmp(item, heads[b].as_ref().expect("best has an item")).is_lt())
            {
                best = Some(i);
            }
        }
        let Some(i) = best else { return Ok(()) };
        f(heads[i].expect("best has an item"))?;
        heads[i] = sources[i].next();
    }
}

/// Entries found in segment `id`, as a run lists them.
fn listed(id: u64, entries: &[Entry]) -> Vec<Listed> {
    (0..)
        .zip(entries)
        .map(|(ordinal, e)| Listed { name: e.name, segment: id, ordinal, offset: e.offset, len: e.len })
        .collect()
}

/// Writes the run of one sealed segment, durably, and returns the segment as it lists it.
fn write_run_of(dir: &Path, id: u64, len: u64, entries: &[Entry]) -> io::Result<Row> {
    let row = Row { id, len, records: u32::try_from(entries.len()).unwrap_or(u32::MAX) };
    let bytes = run::encode(&[row], &mut listed(id, entries));
    disk::replace(&catalog::run_path(dir, id, id), &bytes, true)?;
    Ok(row)
}

/// Locks the sidecar of segment `id` if no process holds it. `None` if one does or it is gone.
fn try_lock_sidecar(dir: &Path, id: u64) -> io::Result<Option<File>> {
    let path = catalog::segment_path(dir, id, SIDECAR);
    let file = match disk::open_append(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        // Windows refuses to open a file that is being removed where the file system cannot
        // free its name at once: its writer is sealing it.
        Err(error) if cfg!(windows) && error.kind() == ErrorKind::PermissionDenied => return Ok(None),
        Err(error) => return Err(error),
    };
    if !tx0_sys::lock::try_lock(&file).at(&path)? {
        return Ok(None);
    }
    // The writer that sealed the segment may have removed the sidecar and let go of it
    // between the opening and the locking: then the lock is on a file that is no longer there.
    match fs::metadata(&path) {
        Ok(meta) if same_file(&meta, &file.metadata().at(&path)?) => Ok(Some(file)),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).at(&path),
    }
}

#[cfg(unix)]
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

#[cfg(not(unix))]
fn same_file(_: &fs::Metadata, _: &fs::Metadata) -> bool {
    true
}

/// The segment a handle appends to.
struct Writer {
    id: u64,
    /// Opened for appending; reads go through the catalog's handle.
    segment: File,
    /// The sidecar, opened for appending and locked for as long as this handle writes.
    sidecar: File,
    /// End of the last record, buffered or not.
    len: u64,
    /// End of what is in the file.
    flushed: u64,
    records: Vec<(Fingerprint, u64)>,
    buffer: Vec<u8>,
    sidecar_buffer: Vec<u8>,
    /// The segment must be sealed before the next append: either a seal began and did not
    /// finish, or a failed write left part of a record in the file.
    sealing: bool,
    /// Segments this writer sealed, since a collection last cleared the list.
    sealed: Vec<u64>,
}

impl Writer {
    /// Takes over the newest unsealed segment that no process writes, if its sidecar lists
    /// exactly what it holds and it has room. Segments whose sidecar disagrees, after a crash,
    /// are sealed by scanning them.
    fn adopt(store: &SegmentStore) -> io::Result<Option<Self>> {
        let view = &store.view;
        let ids: Vec<u64> = read(&view.catalog).active.keys().rev().copied().collect();
        for id in ids {
            let Some(sidecar) = try_lock_sidecar(&view.dir, id)? else { continue };
            let Some((file, file_len)) = catalog::open_segment(&view.dir, id)? else { continue };
            let path = catalog::segment_path(&view.dir, id, SIDECAR);
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Err(error) => return Err(error).at(&path),
            };
            let records: Vec<(Fingerprint, u64)> = format::decode_sidecar(&bytes).collect();
            let end = records
                .iter()
                .try_fold(SEGMENT_HEADER, |end, (_, len)| end.checked_add(RECORD_OVERHEAD + len));
            let whole = bytes.len() % format::SIDECAR_ENTRY == 0 && end == Some(file_len);
            if whole && file_len < store.config.segment_size && records.len() < MAX_RECORDS {
                let mut active = Active::new(file);
                for &(name, len) in &records {
                    active.add(id, name, len);
                }
                active.sidecar = Some(bytes.len() as u64);
                active.own = true;
                write(&view.catalog).active.insert(id, active);
                store.own.store(id, Ordering::Release);
                store.flushed.store(file_len, Ordering::Release);
                return Ok(Some(Self {
                    id,
                    segment: disk::open_append(&catalog::segment_path(&view.dir, id, SEGMENT))?,
                    sidecar,
                    len: file_len,
                    flushed: file_len,
                    records,
                    buffer: Vec::new(),
                    sidecar_buffer: Vec::new(),
                    sealing: false,
                    sealed: Vec::new(),
                }));
            }
            // Full, or a crash left the sidecar behind the segment: seal what the segment holds.
            // A scan stops at the first damaged record; records the sidecar lists after it
            // that still verify are kept as well, as readers found them through the sidecar.
            let (mut entries, mut end) = catalog::scan(&file, SEGMENT_HEADER, file_len)?;
            let mut offset = SEGMENT_HEADER;
            for &(name, len) in &records {
                let location = Location { segment: id, ordinal: 0, offset, len };
                let next = len.checked_add(RECORD_OVERHEAD).and_then(|size| offset.checked_add(size));
                let Some(next) = next.filter(|&next| next <= file_len) else { break };
                if offset >= end && catalog::read_record(&file, location, name)?.is_some() {
                    entries.push(Entry { name, offset, len });
                    end = next;
                }
                offset = next;
            }
            // Windows syncs only through a handle that may write.
            disk::sync(&disk::open_append(&catalog::segment_path(&view.dir, id, SEGMENT))?)?;
            let row = write_run_of(&view.dir, id, end, &entries)?;
            disk::remove(&catalog::segment_path(&view.dir, id, SIDECAR))?;
            drop(sidecar);
            view.publish_sealed(row)?;
        }
        Ok(None)
    }

    /// Claims a new segment with an id above every id in the directory.
    fn claim(store: &SegmentStore) -> io::Result<Self> {
        let view = &store.view;
        let listing = catalog::list(&view.dir)?;
        let catalog_max = {
            let catalog = read(&view.catalog);
            catalog.sealed.keys().chain(catalog.active.keys()).copied().max().unwrap_or(0)
        };
        let mut id = [listing.segments.last(), listing.sidecars.last(), Some(&catalog_max)]
            .into_iter()
            .flatten()
            .copied()
            .max()
            .unwrap_or(0)
            + 1;
        for name in &listing.runs {
            if let Some(last) =
                name.split_once('-').and_then(|(_, rest)| rest.split_once('.')).map(|(last, _)| last)
                && let Ok(last) = u64::from_str_radix(last, 16)
            {
                id = id.max(last + 1);
            }
        }
        loop {
            // The sidecar is the claim: created exclusively, then locked. Should a writer
            // that takes over abandoned segments lock it first, the id is left to it.
            let path = catalog::segment_path(&view.dir, id, SIDECAR);
            let Some(sidecar) = disk::create_new(&path, &[])? else {
                id += 1;
                continue;
            };
            if !tx0_sys::lock::try_lock(&sidecar).at(&path)? {
                id += 1;
                continue;
            }
            let segment_path = catalog::segment_path(&view.dir, id, SEGMENT);
            let Some(segment) = disk::create_new(&segment_path, &format::segment_header(id))? else {
                id += 1;
                continue;
            };
            let mut active = Active::new(File::open(&segment_path).at(&segment_path)?);
            active.own = true;
            write(&view.catalog).active.insert(id, active);
            store.own.store(id, Ordering::Release);
            store.flushed.store(SEGMENT_HEADER, Ordering::Release);
            return Ok(Self {
                id,
                segment,
                sidecar,
                len: SEGMENT_HEADER,
                flushed: SEGMENT_HEADER,
                records: Vec::new(),
                buffer: Vec::new(),
                sidecar_buffer: Vec::new(),
                sealing: false,
                sealed: Vec::new(),
            });
        }
    }

    /// Appends a record, sealing the segment first if the record does not fit. Returns
    /// whether it sealed.
    fn append(&mut self, store: &SegmentStore, name: Fingerprint, payload: &[u8]) -> io::Result<bool> {
        let len = payload.len() as u64;
        let full = self.len.saturating_add(RECORD_OVERHEAD + len) > store.config.segment_size
            || self.records.len() >= MAX_RECORDS;
        let seal = self.sealing || !self.records.is_empty() && full;
        if seal {
            self.seal(store)?;
        }
        format::encode_record(&mut self.buffer, name, payload);
        format::encode_sidecar(&mut self.sidecar_buffer, name, len);
        if let Some(active) = write(&store.view.catalog).active.get_mut(&self.id) {
            active.add(self.id, name, len);
            active.sidecar = Some(active.sidecar.unwrap_or(0) + format::SIDECAR_ENTRY as u64);
        }
        self.len += RECORD_OVERHEAD + len;
        self.records.push((name, len));
        if self.buffer.len() >= BUFFER {
            self.flush(store)?;
        }
        Ok(seal)
    }

    /// Writes the buffered records, then their sidecar entries.
    fn flush(&mut self, store: &SegmentStore) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let dir = &store.view.dir;
        let written = disk::write(&mut self.segment, &self.buffer)
            .at(&catalog::segment_path(dir, self.id, SEGMENT))
            .and_then(|()| {
                disk::write(&mut self.sidecar, &self.sidecar_buffer)
                    .at(&catalog::segment_path(dir, self.id, SIDECAR))
            });
        self.buffer.clear();
        self.sidecar_buffer.clear();
        self.buffer.shrink_to(BUFFER * 2);
        self.sidecar_buffer.shrink_to(BUFFER / 8);
        self.flushed = self.len;
        store.flushed.store(self.len, Ordering::Release);
        if written.is_err() {
            self.sealing = true;
        }
        written
    }

    /// Seals the segment: syncs it, writes its run, removes its sidecar, and claims the next.
    fn seal(&mut self, store: &SegmentStore) -> io::Result<()> {
        self.seal_last(store)?;
        let sealed = std::mem::take(&mut self.sealed);
        *self = Self::claim(store)?;
        self.sealed = sealed;
        Ok(())
    }

    /// Seals the segment without claiming the next, for a writer that ends: syncs it, writes
    /// its run and removes its sidecar.
    fn seal_last(&mut self, store: &SegmentStore) -> io::Result<()> {
        let view = &store.view;
        self.sealing = true;
        self.flush(store)?;
        disk::sync(&self.segment).at(&catalog::segment_path(&view.dir, self.id, SEGMENT))?;
        let mut offset = SEGMENT_HEADER;
        let entries: Vec<Entry> = self
            .records
            .iter()
            .map(|&(name, len)| {
                let entry = Entry { name, offset, len };
                offset += RECORD_OVERHEAD + len;
                entry
            })
            .collect();
        let row = write_run_of(&view.dir, self.id, self.len, &entries)?;
        disk::remove(&catalog::segment_path(&view.dir, self.id, SIDECAR))?;
        view.publish_sealed(row)?;
        self.sealed.push(self.id);
        Ok(())
    }
}

// Locks ignore poisoning. A panic while one is held can leave a catalog that no longer
// matches the files, but since every read is verified, the result is a miss, not wrong data.

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}
