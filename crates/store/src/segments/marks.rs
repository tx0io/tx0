//! Read marks: which records of sealed segments were read since the segment was sealed.
//!
//! A collection keeps the records of a segment that were read, so the store approximates
//! least-recently-used eviction. Reads must not cost a write, so a mark is one bit in memory
//! per record, set with an atomic OR. Marks reach the disk in batches: every [`FLUSH_EVERY`]
//! new marks and when a store is closed, a process replaces its own file under `marks/` with
//! all marks it holds. A collection first merges every marks file, then replaces the files it
//! merged with its own.
//!
//! Marks are hints. A crash loses at most one batch, a process flushing while a collection
//! merges can lose one batch, and a damaged file is ignored. The cost of a lost mark is an
//! object collected earlier than it would have been, never a wrong answer.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};

use super::disk::At;
use super::format::{self, Marks};
use super::{Catalog, disk, lock, read, write};

/// New marks after which a process writes out its marks file.
pub(crate) const FLUSH_EVERY: u64 = 1024;

/// One bit per record of a sealed segment.
pub(crate) struct ReadSet {
    records: u32,
    words: Box<[AtomicU64]>,
}

impl ReadSet {
    pub(crate) fn new(records: u32) -> Self {
        Self { records, words: (0..format::word_count(records)).map(|_| AtomicU64::new(0)).collect() }
    }

    /// Marks record `ordinal` and returns whether it was unmarked.
    pub(crate) fn mark(&self, ordinal: u32) -> bool {
        let bit = 1 << (ordinal % 64);
        // Reading first keeps hot records from bouncing their cache line between threads.
        self.word(ordinal).is_some_and(|word| {
            word.load(Ordering::Relaxed) & bit == 0 && word.fetch_or(bit, Ordering::Relaxed) & bit == 0
        })
    }

    pub(crate) fn is_marked(&self, ordinal: u32) -> bool {
        self.word(ordinal).is_some_and(|word| word.load(Ordering::Relaxed) & (1 << (ordinal % 64)) != 0)
    }

    fn word(&self, ordinal: u32) -> Option<&AtomicU64> {
        if ordinal < self.records { self.words.get((ordinal / 64) as usize) } else { None }
    }

    fn merge(&self, words: &[u64]) {
        for (word, bits) in self.words.iter().zip(words) {
            word.fetch_or(*bits, Ordering::Relaxed);
        }
    }

    fn snapshot(&self) -> Vec<u64> {
        self.words.iter().map(|word| word.load(Ordering::Relaxed)).collect()
    }
}

/// The marks files of a store, and this process's part in them.
pub(crate) struct MarkLog {
    dir: PathBuf,
    /// New marks since the last flush.
    pending: AtomicU64,
    /// This process's marks file, named on its first flush. The lock also serializes flushes.
    own: Mutex<Option<PathBuf>>,
}

impl MarkLog {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self { dir, pending: AtomicU64::new(0), own: Mutex::new(None) }
    }

    /// Counts a new mark. Returns whether a flush is due.
    pub(crate) fn count(&self) -> bool {
        self.pending.fetch_add(1, Ordering::Relaxed) + 1 >= FLUSH_EVERY
    }

    /// Writes all marks this process holds to its marks file.
    pub(crate) fn flush(&self, state: &RwLock<Catalog>) -> io::Result<()> {
        let mut own = lock(&self.own);
        self.flush_locked(&mut own, state)
    }

    fn flush_locked(&self, own: &mut Option<PathBuf>, state: &RwLock<Catalog>) -> io::Result<()> {
        self.pending.store(0, Ordering::Relaxed);
        let marks: Vec<Marks> = read(state)
            .reads
            .iter()
            .filter_map(|(&segment, reads)| {
                let words = reads.snapshot();
                words.iter().any(|&word| word != 0).then_some(Marks {
                    segment,
                    records: reads.records,
                    words,
                })
            })
            .collect();
        if marks.is_empty() && own.is_none() {
            return Ok(());
        }
        let path = match own {
            Some(path) => path,
            None => own.insert(self.claim()?),
        };
        // Marks are hints, so they are not worth a sync: a file torn by a power loss fails
        // its checksum and is ignored.
        disk::replace(path, &format::encode_marks(&marks), false)
    }

    /// Picks a file name no other process uses: process ids are reused over time.
    fn claim(&self) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.dir).at(&self.dir)?;
        let id = process::id();
        let mut n = 0u64;
        loop {
            let path = self.dir.join(format!("{id}-{n}"));
            if disk::claim(&path)? {
                return Ok(path);
            }
            n += 1;
        }
    }

    /// Merges the marks of every process into `state`, then replaces the files merged with
    /// this process's own file.
    pub(crate) fn consolidate(&self, state: &RwLock<Catalog>) -> io::Result<()> {
        let mut own = lock(&self.own);
        let mut merged = Vec::new();
        let items = match fs::read_dir(&self.dir) {
            Ok(items) => items,
            Err(error) if error.kind() == ErrorKind::NotFound => return self.flush_locked(&mut own, state),
            Err(error) => return Err(error).at(&self.dir),
        };
        for item in items {
            let item = item.at(&self.dir)?;
            let path = item.path();
            let named_like_marks = item
                .file_name()
                .to_str()
                .and_then(|name| name.split_once('-'))
                .is_some_and(|(pid, n)| pid.parse::<u32>().is_ok() && n.parse::<u64>().is_ok());
            if !named_like_marks || !item.file_type()?.is_file() {
                continue;
            }
            let bytes = match disk::retry_pending(|| fs::read(&path)) {
                Ok(bytes) => bytes,
                Err(error) if disk::gone(&error) => continue,
                Err(error) => return Err(error).at(&path),
            };
            for marks in format::decode_marks(&bytes).unwrap_or_default() {
                let reads = write(state).read_set(marks.segment);
                if let Some(reads) = reads
                    && reads.records == marks.records
                {
                    reads.merge(&marks.words);
                }
            }
            merged.push(path);
        }
        self.flush_locked(&mut own, state)?;
        for path in merged {
            if own.as_ref() != Some(&path) {
                disk::remove(&path)?;
            }
        }
        Ok(())
    }
}
