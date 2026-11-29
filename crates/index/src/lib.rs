//! File index: what changed since the last scan, without reading unchanged files.
//!
//! The index stores, per file, its size, modification and change times, inode and content
//! fingerprint. A refresh compares these with the file system and reads only files whose
//! metadata differs. This is the scheme git uses for its index, including its answer to
//! the "racy" case: a file written in the same clock tick as the scan that recorded it may
//! change again without changing its metadata. Such entries are never trusted and are read
//! on the next refresh.
//!
//! The scan clock is the modification time of a probe file written at the start of each
//! refresh, so it has the granularity of the file system, not of the system clock. The
//! probe must be on the same file system as the files. Without a probe that can be written
//! (an empty path, or a read-only directory), the scan clock is the system clock less
//! [`CLOCK_MARGIN_NS`], so files changed shortly before a scan are read again on the next.
//!
//! Paths are relative to the root, separated by `/` and sorted bytewise. Directories named
//! `.git` and symbolic links are not followed, and by default files excluded by `.gitignore`
//! rules are not listed (see [`ignore`]) unless git tracks them (see [`git`]). Directories are listed and files are read in
//! parallel. Names that are not valid UTF-8 are reported
//! in [`Changes::skipped`], never silently dropped.

use std::cell::RefCell;
use std::fs;
use std::io::{self, Read};
use std::path::Path;

use tx0_fingerprint::{Domain, Fingerprint};
use tx0_format::{SectionsWriter, TableWriter};

pub mod git;
pub mod ignore;
mod scope;
mod tree;
mod walk;

pub use scope::Scope;
pub use tree::{Tree, TreeDiff};
use walk::Hash;
pub use walk::{Counts, Options};

/// Domain of content fingerprints. Changing it invalidates every cache.
pub const CONTENT_DOMAIN: &str = "tx0 file content v1";

const KIND: [u8; 4] = *b"INDX";
const VERSION: u32 = 2;

// An encoded index has three sections: a table with one record of index-wide fields, the
// paths in order as a string pool, and a table with one record per path. Fields are at
// these offsets within their records.
const META_SIZE: usize = 8;
const SCANNED_AT: usize = 0;
const ENTRY_SIZE: usize = 64;
const SIZE: usize = 0;
const MTIME: usize = 8;
const CTIME: usize = 16;
const INODE: usize = 24;
const CONTENT: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stat {
    pub size: u64,
    pub mtime_ns: i64,
    pub ctime_ns: i64,
    pub inode: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub stat: Stat,
    pub content: Fingerprint,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Index {
    entries: Vec<Entry>,
    scanned_at_ns: i64,
}

/// Result of a refresh. All path lists are sorted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub removed: Vec<String>,
    pub skipped: Vec<String>,
    /// Directories below the root that could not be listed (no permission, protected by the
    /// system, held by another program), with a trailing `/` and the reason, sorted. Nothing
    /// below them is in the index until they can be listed again.
    pub unreadable: Vec<(String, String)>,
    /// Files whose content is the same as before.
    pub unchanged: usize,
    /// Files that had to be read.
    pub read: usize,
}

impl Changes {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.modified.is_empty() && self.removed.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    NotAnIndex,
    UnknownFormat(u32),
    Checksum,
    Malformed,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => f.write_str("index is truncated"),
            Self::NotAnIndex => f.write_str("not an index file"),
            Self::UnknownFormat(v) => write!(f, "unknown index format {v}"),
            Self::Checksum => f.write_str("index checksum does not match"),
            Self::Malformed => f.write_str("index entries are malformed"),
        }
    }
}

impl std::error::Error for DecodeError {}

impl Index {
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Entry> {
        self.entries.binary_search_by(|e| e.path.as_str().cmp(path)).ok().map(|i| &self.entries[i])
    }

    /// Brings the index up to date with the files under `root`, with default [`Options`].
    ///
    /// # Errors
    ///
    /// On file system errors. The index is unchanged in that case.
    pub fn refresh(&mut self, root: &Path, clock_probe: &Path) -> io::Result<Changes> {
        self.refresh_with(root, clock_probe, Options::default())
    }

    /// Brings the index up to date with the files under `root`.
    ///
    /// A file that is there but cannot be read (no permission, or locked by another program)
    /// does not fail the refresh: it is recorded by its metadata (see
    /// [`metadata_fingerprint`]), so whoever reads it next finds out why, and the next refresh
    /// tries again. A directory below the root that cannot be listed is left out with
    /// everything below it and named in [`Changes::unreadable`].
    ///
    /// # Errors
    ///
    /// On file system errors. The index is unchanged in that case.
    pub fn refresh_with(&mut self, root: &Path, clock_probe: &Path, options: Options) -> io::Result<Changes> {
        self.refresh_counted(root, clock_probe, options, None)
    }

    /// [`Index::refresh_with`], counting in `counts` how far it has come.
    ///
    /// # Errors
    ///
    /// On file system errors. The index is unchanged in that case.
    pub fn refresh_counted(
        &mut self,
        root: &Path,
        clock_probe: &Path,
        options: Options,
        counts: Option<&Counts>,
    ) -> io::Result<Changes> {
        let scanned_at_ns = probe_clock(clock_probe);
        let mut changes = Changes::default();
        let walk::Walked { mut files, skipped, mut unreadable } = walk::walk(root, options, counts)?;
        unreadable.sort_unstable();
        changes.unreadable = unreadable;
        files.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        changes.skipped = skipped;
        changes.skipped.sort_unstable();

        // Pair every file with the position of its previous entry, if any.
        let mut paired = Vec::with_capacity(files.len());
        let mut next_old = 0;
        for (path, stat) in files {
            while self.entries.get(next_old).is_some_and(|e| e.path < path) {
                changes.removed.push(self.entries[next_old].path.clone());
                next_old += 1;
            }
            let previous = (self.entries.get(next_old).is_some_and(|e| e.path == path)).then(|| {
                next_old += 1;
                next_old - 1
            });
            let relevant = options.relevant.is_none_or(|relevant| relevant(&path));
            let read = match previous.map(|i| &self.entries[i]) {
                // A file that matters and was last recorded by its metadata is read now.
                Some(entry) if entry.stat == stat && self.trusted(entry) => {
                    relevant && entry.content == metadata_fingerprint(&path, &stat)
                }
                // Recorded too soon after its last change to be trusted: read again.
                Some(entry) if entry.stat == stat => true,
                // Other files are told apart by their metadata, unless it is too recent:
                // then a change within the same clock tick would go unseen.
                _ => relevant || !settled(&stat, scanned_at_ns),
            };
            // A file that matters and needs reading is left to the caller when it asks.
            let later = read && relevant && options.hash_later;
            paired.push((path, stat, previous, read && !later, later));
        }
        changes.removed.extend(self.entries[next_old..].iter().map(|e| e.path.clone()));
        // Leaving files to the caller pays when most must be read, as in a first check. When
        // only a few changed, they are read here, so that every other answer that depends on
        // contents, such as whether a kept report still holds, sees them at once.
        let later_count = paired.iter().filter(|p| p.4).count();
        if later_count <= (paired.len() / 8).max(HASH_HERE) {
            for p in &mut paired {
                if p.4 {
                    (p.3, p.4) = (true, false);
                }
            }
        }

        let to_read: Vec<&str> = paired.iter().filter(|p| p.3).map(|p| p.0.as_str()).collect();
        let mut read = walk::fingerprint_all(root, &to_read, options.threads, counts).into_iter();
        drop(to_read);

        // Nothing can fail from here on, so the old entries can be moved instead of copied.
        let mut old: Vec<Option<Entry>> = std::mem::take(&mut self.entries).into_iter().map(Some).collect();
        let mut entries = Vec::with_capacity(paired.len());
        for (path, stat, previous, needs_read, later) in paired {
            let previous = previous.and_then(|i| old[i].take());
            if later {
                let content = metadata_fingerprint(&path, &stat);
                match previous {
                    Some(previous) if previous.content == content => changes.unchanged += 1,
                    Some(_) => changes.modified.push(path.clone()),
                    None => changes.added.push(path.clone()),
                }
                entries.push(Entry { path, stat, content });
                continue;
            }
            if !needs_read {
                match previous {
                    // Unchanged metadata keeps whatever was recorded, read or not.
                    Some(previous) if previous.stat == stat => {
                        changes.unchanged += 1;
                        entries.push(previous);
                    }
                    previous => {
                        let content = metadata_fingerprint(&path, &stat);
                        if previous.is_some() {
                            changes.modified.push(path.clone());
                        } else {
                            changes.added.push(path.clone());
                        }
                        entries.push(Entry { path, stat, content });
                    }
                }
                continue;
            }
            let content = match read.next() {
                Some(Hash::Content(content)) => {
                    changes.read += 1;
                    content
                }
                // Locked or not permitted: recorded by its metadata, as a file left to the
                // caller is, so the caller's own reading reports it and the next refresh reads
                // it again.
                Some(Hash::Unreadable) => metadata_fingerprint(&path, &stat),
                // Removed between listing and reading: it is not part of this scan.
                Some(Hash::Gone) | None => {
                    if previous.is_some() {
                        changes.removed.push(path);
                    }
                    continue;
                }
            };
            match previous {
                Some(previous) if previous.content == content => changes.unchanged += 1,
                Some(_) => changes.modified.push(path.clone()),
                None => changes.added.push(path.clone()),
            }
            entries.push(Entry { path, stat, content });
        }
        changes.removed.sort_unstable();

        self.entries = entries;
        self.scanned_at_ns = scanned_at_ns;
        Ok(changes)
    }

    /// Records the content fingerprint of a file that a refresh with
    /// [`Options::hash_later`] left unhashed, if its entry is still the one left: same
    /// metadata, metadata fingerprint. Returns whether the entry changed.
    pub fn record_content(&mut self, path: &str, content: Fingerprint) -> bool {
        let Ok(i) = self.entries.binary_search_by(|e| e.path.as_str().cmp(path)) else { return false };
        let entry = &mut self.entries[i];
        if entry.content != metadata_fingerprint(&entry.path, &entry.stat) || entry.content == content {
            return false;
        }
        entry.content = content;
        true
    }

    /// Brings the entries for the given files up to date, and nothing else. This is what
    /// keeps an index current from change notifications.
    ///
    /// `paths` are files relative to the root of `scope`; directories are not looked into
    /// (a new or moved directory needs a full [`Index::refresh_with`]). The scan clock is not
    /// advanced, so entries written here are verified again by the next full refresh.
    ///
    /// # Errors
    ///
    /// On file system errors other than a file that no longer exists or cannot be read,
    /// which is recorded as [`Index::refresh_with`] records it.
    pub fn refresh_paths(&mut self, scope: &mut Scope, paths: &[String]) -> io::Result<Changes> {
        let mut paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        paths.sort_unstable();
        paths.dedup();
        let mut changes = Changes::default();
        for path in paths {
            let position = self.entries.binary_search_by(|e| e.path.as_str().cmp(path));
            let meta = match fs::symlink_metadata(scope.root().join(path)) {
                Ok(meta) => Some(meta),
                // Below a directory that cannot be entered, as a full refresh leaves it out.
                Err(error)
                    if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied) =>
                {
                    None
                }
                Err(error) => return Err(error),
            };
            let present = meta.filter(|m| m.is_file() && scope.includes(path, false));
            match (position, present) {
                (Ok(i), None) => {
                    self.entries.remove(i);
                    changes.removed.push(path.to_owned());
                }
                (Err(_), None) => {}
                (found, Some(meta)) => {
                    let stat = stat_of(&meta);
                    // An entry recorded by its metadata (a file that could not be read) is
                    // read again even with the same metadata: a lock goes without a trace.
                    if let Ok(i) = found
                        && self.entries[i].stat == stat
                        && self.trusted(&self.entries[i])
                        && self.entries[i].content != metadata_fingerprint(path, &stat)
                    {
                        changes.unchanged += 1;
                        continue;
                    }
                    let content = match Hash::of(&scope.root().join(path)) {
                        Hash::Content(content) => {
                            changes.read += 1;
                            content
                        }
                        Hash::Unreadable => metadata_fingerprint(path, &stat),
                        Hash::Gone => {
                            if let Ok(i) = found {
                                self.entries.remove(i);
                                changes.removed.push(path.to_owned());
                            }
                            continue;
                        }
                    };
                    let entry = Entry { path: path.to_owned(), stat, content };
                    match found {
                        Ok(i) => {
                            if self.entries[i].content == content {
                                changes.unchanged += 1;
                            } else {
                                changes.modified.push(path.to_owned());
                            }
                            self.entries[i] = entry;
                        }
                        Err(i) => {
                            changes.added.push(path.to_owned());
                            self.entries.insert(i, entry);
                        }
                    }
                }
            }
        }
        Ok(changes)
    }

    /// The entries a full refresh would make for the given files, read from the file system
    /// without an index: only these files are looked at. Paths that are not files of the
    /// tree (missing, ignored, directories, symbolic links) are left out. The result is
    /// sorted.
    ///
    /// This is how a check of a few named files avoids walking the tree. Reading a file to
    /// fingerprint it costs less than loading the index of a large tree.
    ///
    /// # Errors
    ///
    /// On file system errors other than a file that no longer exists or cannot be read,
    /// which is recorded as [`Index::refresh_with`] records it.
    pub fn entries_of(scope: &mut Scope, paths: &[String]) -> io::Result<Vec<Entry>> {
        let mut paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        paths.sort_unstable();
        paths.dedup();
        let mut entries = Vec::with_capacity(paths.len());
        for path in paths {
            let full = scope.root().join(path);
            let meta = match fs::symlink_metadata(&full) {
                Ok(meta) => meta,
                Err(error)
                    if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied) =>
                {
                    continue;
                }
                Err(error) => return Err(error),
            };
            if !meta.is_file() || !scope.includes(path, false) {
                continue;
            }
            let stat = stat_of(&meta);
            let content = match Hash::of(&full) {
                Hash::Content(content) => content,
                Hash::Unreadable => metadata_fingerprint(path, &stat),
                Hash::Gone => continue,
            };
            entries.push(Entry { path: path.to_owned(), stat, content });
        }
        Ok(entries)
    }

    /// An entry can be trusted if it was last modified strictly before the scan that
    /// recorded it began.
    fn trusted(&self, entry: &Entry) -> bool {
        entry.stat.mtime_ns.max(entry.stat.ctime_ns) < self.scanned_at_ns
    }

    /// # Panics
    ///
    /// If the encoded index would be 4 GiB or larger.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut meta = TableWriter::new(META_SIZE);
        meta.push(|r| r.i64(SCANNED_AT, self.scanned_at_ns));
        let mut stats = TableWriter::new(ENTRY_SIZE);
        for entry in &self.entries {
            stats.push(|r| {
                r.u64(SIZE, entry.stat.size);
                r.i64(MTIME, entry.stat.mtime_ns);
                r.i64(CTIME, entry.stat.ctime_ns);
                r.u64(INODE, entry.stat.inode);
                r.bytes(CONTENT, entry.content.as_bytes());
            });
        }
        let mut root = SectionsWriter::new();
        root.table(&meta);
        root.strings(self.entries.iter().map(|e| e.path.as_str()));
        root.table(&stats);
        root.finish(KIND, VERSION)
    }

    /// # Errors
    ///
    /// If the bytes are not an index of this format, are damaged, or are not sorted.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let [meta, paths, stats] = tx0_format::open(bytes, KIND, VERSION).and_then(|s| s.exactly())?;
        let (meta, paths, stats) = (meta.table(META_SIZE)?, paths.strings()?, stats.table(ENTRY_SIZE)?);
        let (Some(meta), 1) = (meta.get(0), meta.len()) else {
            return Err(DecodeError::Malformed);
        };
        if paths.len() != stats.len() || paths.iter().zip(paths.iter().skip(1)).any(|(a, b)| a >= b) {
            return Err(DecodeError::Malformed);
        }
        let entries = paths
            .iter()
            .zip(stats.iter())
            .map(|(path, r)| Entry {
                path: path.to_owned(),
                stat: Stat {
                    size: r.u64(SIZE),
                    mtime_ns: r.i64(MTIME),
                    ctime_ns: r.i64(CTIME),
                    inode: r.u64(INODE),
                },
                content: Fingerprint::from_bytes(*r.bytes(CONTENT)),
            })
            .collect();
        Ok(Self { entries, scanned_at_ns: meta.i64(SCANNED_AT) })
    }
}

impl From<tx0_format::Error> for DecodeError {
    fn from(error: tx0_format::Error) -> Self {
        match error {
            tx0_format::Error::Truncated => Self::Truncated,
            tx0_format::Error::NotAnArtifact | tx0_format::Error::Kind(_) => Self::NotAnIndex,
            tx0_format::Error::Version(version) => Self::UnknownFormat(version),
            tx0_format::Error::Checksum => Self::Checksum,
            tx0_format::Error::Malformed(_) => Self::Malformed,
        }
    }
}

/// Up to this many files that need reading are read by a refresh even when the caller asked
/// to hash them itself (see [`Options::hash_later`]).
const HASH_HERE: usize = 1024;

/// Whether a file with this metadata, seen by a scan that began at `scanned_at_ns`, was last
/// changed before that scan began, so that a later change must change the metadata.
fn settled(stat: &Stat, scanned_at_ns: i64) -> bool {
    stat.mtime_ns.max(stat.ctime_ns) < scanned_at_ns
}

/// The fingerprint that stands for the content of a file whose content does not matter
/// (see [`Options::relevant`]): its path and metadata, in a domain of their own, so that it
/// never equals a content fingerprint and a file that comes to matter is read.
#[must_use]
pub fn metadata_fingerprint(path: &str, stat: &Stat) -> Fingerprint {
    static DOMAIN: Domain = Domain::new("tx0 file metadata v1");
    let mut hasher = DOMAIN.hasher();
    hasher.write(path);
    hasher.write(&(stat.size, stat.mtime_ns, stat.ctime_ns, stat.inode));
    hasher.finish()
}

/// Fingerprint of a file's content.
///
/// # Errors
///
/// If the file cannot be read.
pub fn fingerprint_file(path: &Path) -> io::Result<Fingerprint> {
    thread_local! {
        /// The read buffer of this thread. A fresh one per file would be zeroed each time,
        /// which costs more than hashing most source files.
        static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }
    static CONTENT: Domain = Domain::new(CONTENT_DOMAIN);
    let mut file = fs::File::open(path)?;
    let mut hasher = CONTENT.hasher();
    BUFFER.with(|buffer| {
        let mut buffer = buffer.borrow_mut();
        if buffer.is_empty() {
            buffer.resize(64 * 1024, 0);
        }
        loop {
            match file.read(&mut buffer) {
                Ok(0) => return Ok(hasher.finish()),
                Ok(n) => hasher.write_raw(&buffer[..n]),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    })
}

/// How much earlier than the system clock the scan clock is taken without a probe.
pub const CLOCK_MARGIN_NS: i64 = 2_000_000_000;

fn probe_clock(probe: &Path) -> i64 {
    if !probe.as_os_str().is_empty()
        && let Ok(meta) = fs::write(probe, b"tx0").and_then(|()| fs::metadata(probe))
    {
        return stat_of(&meta).mtime_ns;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    i64::try_from(now.as_nanos()).unwrap_or(i64::MAX).saturating_sub(CLOCK_MARGIN_NS)
}

#[cfg(unix)]
pub(crate) fn stat_of(meta: &fs::Metadata) -> Stat {
    use std::os::unix::fs::MetadataExt;
    let ns = |s: i64, n: i64| s.saturating_mul(1_000_000_000).saturating_add(n);
    Stat {
        size: meta.len(),
        mtime_ns: ns(meta.mtime(), meta.mtime_nsec()),
        ctime_ns: ns(meta.ctime(), meta.ctime_nsec()),
        inode: meta.ino(),
    }
}

#[cfg(not(unix))]
pub(crate) fn stat_of(meta: &fs::Metadata) -> Stat {
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX));
    Stat { size: meta.len(), mtime_ns, ctime_ns: mtime_ns, inode: 0 }
}
