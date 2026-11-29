//! A store as a cache: written where possible, read where not.

use std::io;
use std::path::Path;

use tx0_fingerprint::Fingerprint;

use crate::{Collected, Config, SegmentReader, SegmentStore, Stats};

/// A segment store opened for writing, or, where the directory cannot be written, for
/// reading only. A cache that cannot be used at all is no cache: callers hold an
/// `Option<Cache>` and work without one.
#[derive(Debug)]
// A process holds one or two of these; boxing the larger would only add an indirection.
#[allow(clippy::large_enum_variant)]
pub enum Cache {
    Write(SegmentStore),
    Read(SegmentReader),
}

impl Cache {
    /// Opens the store at `root` for writing, or for reading if that fails, or gives `None` if
    /// it cannot be read either. A store that turns out not to be writable when something is
    /// stored is then only read; nothing is ever written elsewhere instead.
    #[must_use]
    pub fn open(root: &Path, config: Config) -> Option<Self> {
        match SegmentStore::open(root, config) {
            Ok(store) => Some(Self::Write(store)),
            Err(_) => SegmentReader::open(root).ok().map(Self::Read),
        }
    }

    /// Reads an object and hands its bytes to `f`.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn get_with<R>(&self, name: Fingerprint, f: impl FnOnce(&[u8]) -> R) -> io::Result<Option<R>> {
        match self {
            Self::Write(store) => store.get_with(name, f),
            Self::Read(reader) => reader.get_with(name, f),
        }
    }

    /// Reads an object into a buffer of its own.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn get(&self, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
        match self {
            Self::Write(store) => store.get(name),
            Self::Read(reader) => reader.get(name),
        }
    }

    /// Whether an object is stored.
    #[must_use]
    pub fn contains(&self, name: Fingerprint) -> bool {
        match self {
            Self::Write(store) => store.contains(name),
            Self::Read(reader) => reader.contains(name),
        }
    }

    /// Stores an object; a cache opened for reading drops it.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn insert(&self, name: Fingerprint, bytes: &[u8]) -> io::Result<()> {
        match self {
            Self::Write(store) => store.insert(name, bytes),
            Self::Read(_) => Ok(()),
        }
    }

    /// Writes buffered objects out; see [`SegmentStore::sync`].
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn sync(&self) -> io::Result<()> {
        match self {
            Self::Write(store) => store.sync(),
            Self::Read(_) => Ok(()),
        }
    }

    /// Stores an object if the store takes it. A cache only saves work, so a write that fails
    /// costs no more than the reuse of this object; this is for callers that could only
    /// ignore the error of [`Cache::insert`].
    pub fn offer(&self, name: Fingerprint, bytes: &[u8]) {
        // Losing a cache entry is harmless, see above.
        drop(self.insert(name, bytes));
    }

    /// Writes buffered objects out if it can, for the reason [`Cache::offer`] gives.
    pub fn offer_sync(&self) {
        drop(self.sync());
    }

    /// Catches up with other processes.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn refresh(&self) -> io::Result<()> {
        match self {
            Self::Write(store) => store.refresh(),
            Self::Read(reader) => reader.refresh(),
        }
    }

    /// Collects down to `budget` bytes; a cache opened for reading does nothing.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn collect(&self, budget: u64) -> io::Result<Collected> {
        match self {
            Self::Write(store) => store.collect(budget),
            Self::Read(_) => Ok(Collected::default()),
        }
    }

    #[must_use]
    pub fn writable(&self) -> bool {
        matches!(self, Self::Write(_))
    }

    #[must_use]
    pub fn stats(&self) -> Stats {
        match self {
            Self::Write(store) => store.stats(),
            Self::Read(reader) => reader.stats(),
        }
    }
}
