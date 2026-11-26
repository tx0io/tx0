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
//! `.git` and symbolic links are not followed. Names that are not valid UTF-8 are reported
//! in [`Changes::skipped`], never silently dropped.

use std::fs;
use std::io;
use std::path::Path;

use tx0_fingerprint::Fingerprint;
use tx0_format::{SectionsWriter, TableWriter};

mod tree;

pub use tree::{Tree, TreeDiff};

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

    /// Brings the index up to date with the files under `root`.
    ///
    /// # Errors
    ///
    /// On file system errors. The index is unchanged in that case.
    pub fn refresh(&mut self, root: &Path, clock_probe: &Path) -> io::Result<Changes> {
        let scanned_at_ns = probe_clock(clock_probe)?;
        let mut changes = Changes::default();
        let mut files = Vec::new();
        walk(root, "", &mut files, &mut changes.skipped)?;
        files.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        changes.skipped.sort_unstable();

        let mut old = self.entries.iter().peekable();
        let mut entries = Vec::with_capacity(files.len());
        for (path, stat) in files {
            while let Some(gone) = old.next_if(|e| e.path < path) {
                changes.removed.push(gone.path.clone());
            }
            let previous = old.next_if(|e| e.path == path);
            if let Some(previous) = previous
                && previous.stat == stat
                && self.trusted(previous)
            {
                changes.unchanged += 1;
                entries.push(previous.clone());
                continue;
            }
            let content = fingerprint_file(&root.join(&path))?;
            changes.read += 1;
            match previous {
                Some(previous) if previous.content == content => changes.unchanged += 1,
                Some(_) => changes.modified.push(path.clone()),
                None => changes.added.push(path.clone()),
            }
            entries.push(Entry { path, stat, content });
        }
        changes.removed.extend(old.map(|e| e.path.clone()));

        self.entries = entries;
        self.scanned_at_ns = scanned_at_ns;
        Ok(changes)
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

/// Fingerprint of a file's content.
///
/// # Errors
///
/// If the file cannot be read.
pub fn fingerprint_file(path: &Path) -> io::Result<Fingerprint> {
    Ok(Fingerprint::of_bytes(CONTENT_DOMAIN, &fs::read(path)?))
}

fn probe_clock(probe: &Path) -> io::Result<i64> {
    fs::write(probe, b"tx0")?;
    Ok(stat_of(&fs::metadata(probe)?).mtime_ns)
}

fn walk(
    dir: &Path,
    prefix: &str,
    files: &mut Vec<(String, Stat)>,
    skipped: &mut Vec<String>,
) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let name = item.file_name();
        let Some(name) = name.to_str() else {
            skipped.push(format!("{prefix}{}", name.to_string_lossy()));
            continue;
        };
        let kind = item.file_type()?;
        if kind.is_dir() {
            if name != ".git" {
                walk(&item.path(), &format!("{prefix}{name}/"), files, skipped)?;
            }
        } else if kind.is_file() {
            files.push((format!("{prefix}{name}"), stat_of(&item.metadata()?)));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn stat_of(meta: &fs::Metadata) -> Stat {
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
fn stat_of(meta: &fs::Metadata) -> Stat {
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX));
    Stat { size: meta.len(), mtime_ns, ctime_ns: mtime_ns, inode: 0 }
}
