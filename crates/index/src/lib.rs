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

mod tree;

pub use tree::{Tree, TreeDiff};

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
