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
//! probe must be on the same file system as the files.
//!
//! Paths are relative to the root, separated by `/` and sorted bytewise. Directories named
//! `.git` and symbolic links are not followed, and by default files excluded by `.gitignore`
//! rules are not listed (see [`ignore`]) unless git tracks them (see [`git`]). Directories are listed and files are read in
//! parallel. Names that are not valid UTF-8 are reported
//! in [`Changes::skipped`], never silently dropped.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

use tx0_fingerprint::{Fingerprint, StableHasher};

pub mod git;
pub mod ignore;
mod scope;
mod tree;
mod walk;

pub use scope::Scope;
pub use tree::{Tree, TreeDiff};
pub use walk::Options;

/// Domain of content fingerprints. Changing it invalidates every cache.
pub const CONTENT_DOMAIN: &str = "tx0 file content v1";

const MAGIC: &[u8; 4] = b"TX0I";
const FORMAT: u32 = 1;
const CHECKSUM_DOMAIN: &str = "tx0 index checksum v1";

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
    /// # Errors
    ///
    /// On file system errors. The index is unchanged in that case.
    pub fn refresh_with(&mut self, root: &Path, clock_probe: &Path, options: Options) -> io::Result<Changes> {
        let scanned_at_ns = probe_clock(clock_probe)?;
        let mut changes = Changes::default();
        let walk::Walked { mut files, skipped } = walk::walk(root, options)?;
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
            let trusted =
                previous.is_some_and(|i| self.entries[i].stat == stat && self.trusted(&self.entries[i]));
            paired.push((path, stat, previous, trusted));
        }
        changes.removed.extend(self.entries[next_old..].iter().map(|e| e.path.clone()));

        let to_read: Vec<&str> = paired.iter().filter(|p| !p.3).map(|p| p.0.as_str()).collect();
        let mut read = walk::fingerprint_all(root, &to_read, options.threads)?.into_iter();
        drop(to_read);

        // Nothing can fail from here on, so the old entries can be moved instead of copied.
        let mut old: Vec<Option<Entry>> = std::mem::take(&mut self.entries).into_iter().map(Some).collect();
        let mut entries = Vec::with_capacity(paired.len());
        for (path, stat, previous, trusted) in paired {
            let previous = previous.and_then(|i| old[i].take());
            if trusted && let Some(previous) = previous {
                changes.unchanged += 1;
                entries.push(previous);
                continue;
            }
            let Some(content) = read.next().flatten() else {
                // Removed between listing and reading: it is not part of this scan.
                if previous.is_some() {
                    changes.removed.push(path);
                }
                continue;
            };
            changes.read += 1;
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

    /// Brings the entries for the given files up to date, and nothing else. This is what
    /// keeps an index current from change notifications.
    ///
    /// `paths` are files relative to the root of `scope`; directories are not looked into
    /// (a new or moved directory needs a full [`Index::refresh_with`]). The scan clock is not
    /// advanced, so entries written here are verified again by the next full refresh.
    ///
    /// # Errors
    ///
    /// On file system errors other than a file that no longer exists.
    pub fn refresh_paths(&mut self, scope: &mut Scope, paths: &[String]) -> io::Result<Changes> {
        let mut paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        paths.sort_unstable();
        paths.dedup();
        let mut changes = Changes::default();
        for path in paths {
            let position = self.entries.binary_search_by(|e| e.path.as_str().cmp(path));
            let meta = match fs::symlink_metadata(scope.root().join(path)) {
                Ok(meta) => Some(meta),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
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
                    if let Ok(i) = found
                        && self.entries[i].stat == stat
                        && self.trusted(&self.entries[i])
                    {
                        changes.unchanged += 1;
                        continue;
                    }
                    let content = match fingerprint_file(&scope.root().join(path)) {
                        Ok(content) => content,
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {
                            if let Ok(i) = found {
                                self.entries.remove(i);
                                changes.removed.push(path.to_owned());
                            }
                            continue;
                        }
                        Err(error) => return Err(error),
                    };
                    changes.read += 1;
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

    /// An entry can be trusted if it was last modified strictly before the scan that
    /// recorded it began.
    fn trusted(&self, entry: &Entry) -> bool {
        entry.stat.mtime_ns.max(entry.stat.ctime_ns) < self.scanned_at_ns
    }

    /// # Panics
    ///
    /// If a path is longer than 4 GiB.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(32 + self.entries.len() * 96);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.extend_from_slice(&self.scanned_at_ns.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u64).to_le_bytes());
        for entry in &self.entries {
            let path = entry.path.as_bytes();
            out.extend_from_slice(&u32::try_from(path.len()).expect("path shorter than 4 GiB").to_le_bytes());
            out.extend_from_slice(path);
            out.extend_from_slice(&entry.stat.size.to_le_bytes());
            out.extend_from_slice(&entry.stat.mtime_ns.to_le_bytes());
            out.extend_from_slice(&entry.stat.ctime_ns.to_le_bytes());
            out.extend_from_slice(&entry.stat.inode.to_le_bytes());
            out.extend_from_slice(entry.content.as_bytes());
        }
        let checksum = Fingerprint::of_bytes(CHECKSUM_DOMAIN, &out);
        out.extend_from_slice(checksum.as_bytes());
        out
    }

    /// # Errors
    ///
    /// If the bytes are not an index of this format, are damaged, or are not sorted.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let body_len = bytes.len().checked_sub(32).ok_or(DecodeError::Truncated)?;
        let (body, checksum) = bytes.split_at(body_len);
        let mut r = Reader(body);
        if r.take(4)? != MAGIC {
            return Err(DecodeError::NotAnIndex);
        }
        let format = r.u32()?;
        if format != FORMAT {
            return Err(DecodeError::UnknownFormat(format));
        }
        if Fingerprint::of_bytes(CHECKSUM_DOMAIN, body).as_bytes() != checksum {
            return Err(DecodeError::Checksum);
        }
        let scanned_at_ns = r.i64()?;
        let count = r.u64()?;
        let mut entries: Vec<Entry> = Vec::new();
        for _ in 0..count {
            let len = usize::try_from(r.u32()?).map_err(|_| DecodeError::Malformed)?;
            let path = String::from_utf8(r.take(len)?.to_vec()).map_err(|_| DecodeError::Malformed)?;
            if entries.last().is_some_and(|last| last.path >= path) {
                return Err(DecodeError::Malformed);
            }
            let stat = Stat { size: r.u64()?, mtime_ns: r.i64()?, ctime_ns: r.i64()?, inode: r.u64()? };
            let content = Fingerprint::from_bytes(r.array()?);
            entries.push(Entry { path, stat, content });
        }
        if !r.0.is_empty() {
            return Err(DecodeError::Malformed);
        }
        Ok(Self { entries, scanned_at_ns })
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.0.len() < n {
            return Err(DecodeError::Truncated);
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        self.take(N)?.try_into().map_err(|_| DecodeError::Truncated)
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64, DecodeError> {
        self.array().map(u64::from_le_bytes)
    }

    fn i64(&mut self) -> Result<i64, DecodeError> {
        self.array().map(i64::from_le_bytes)
    }
}

/// Fingerprint of a file's content.
///
/// # Errors
///
/// If the file cannot be read.
pub fn fingerprint_file(path: &Path) -> io::Result<Fingerprint> {
    let mut file = fs::File::open(path)?;
    let mut hasher = StableHasher::new(CONTENT_DOMAIN);
    let mut buffer = vec![0; 256 * 1024];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return Ok(hasher.finish()),
            Ok(n) => hasher.write_raw(&buffer[..n]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

fn probe_clock(probe: &Path) -> io::Result<i64> {
    fs::write(probe, b"tx0")?;
    Ok(stat_of(&fs::metadata(probe)?).mtime_ns)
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
