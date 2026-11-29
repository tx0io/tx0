//! Parallel traversal of a directory tree, and parallel hashing of the files that need it.
//!
//! Directories are processed by a fixed number of threads that share a queue. Each thread
//! keeps its own results, and the caller sorts the union, so the outcome does not depend on
//! which thread saw which directory.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use tx0_fingerprint::Fingerprint;

use crate::ignore::{Rules, Verdict};
use crate::{Stat, fingerprint_file, stat_of};

/// How a refresh traverses the tree.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Follow `.gitignore` files and `.git/info/exclude`.
    pub ignore_files: bool,
    /// Number of threads, at least one.
    pub threads: usize,
    /// The files whose content matters, by path, such as those some language pack analyzes;
    /// `None` for every file. A full refresh reads and hashes only these; the others are
    /// told apart by their metadata (see [`crate::Index::refresh_with`]).
    pub relevant: Option<fn(&str) -> bool>,
    /// Leave the relevant files that need reading to the caller, which reads them anyway:
    /// they get the metadata fingerprint (see [`crate::metadata_fingerprint`]), and the caller
    /// hashes what it reads and records it with [`crate::Index::record_content`].
    pub hash_later: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            ignore_files: true,
            threads: tx0_parallel::threads().min(32),
            relevant: None,
            hash_later: false,
        }
    }
}

/// How far a refresh has come, for a display that reads it from another thread. The walk
/// adds the files of each directory it lists, so counting costs one atomic addition per
/// directory, and the reading one per file it reads.
#[derive(Debug, Default)]
pub struct Counts {
    listed: AtomicUsize,
    walked: AtomicBool,
    to_read: AtomicUsize,
    read: AtomicUsize,
}

impl Counts {
    /// Files listed so far.
    #[must_use]
    pub fn listed(&self) -> usize {
        self.listed.load(Ordering::Relaxed)
    }

    /// `None` while the tree is listed; then the files that are read because their metadata
    /// changed, and how many of them were read (or are being read).
    #[must_use]
    pub fn reading(&self) -> Option<(usize, usize)> {
        if !self.walked.load(Ordering::Acquire) {
            return None;
        }
        let total = self.to_read.load(Ordering::Relaxed);
        Some((self.read.load(Ordering::Relaxed).min(total), total))
    }

    pub(crate) fn start_reading(&self, total: usize) {
        self.read.store(0, Ordering::Relaxed);
        self.to_read.store(total, Ordering::Relaxed);
        self.walked.store(true, Ordering::Release);
    }
}

/// Directories listed on the calling thread before helpers are started: a small tree is
/// done before starting threads would pay off, and an empty one starts none.
const ALONE: usize = 64;

/// Ignore rules that apply to a directory, from the root down. Each set is paired with the
/// length of the path prefix of the directory it belongs to.
type Chain = Arc<Vec<(usize, Arc<Rules>)>>;

struct Job {
    dir: PathBuf,
    prefix: String,
    chain: Chain,
    /// The directory itself is ignored and is visited only for the tracked files below it.
    excluded: bool,
}

/// What decides whether a path is listed.
#[derive(Debug)]
pub(crate) struct Filter {
    /// Paths tracked by git, sorted. They are listed even when an ignore rule matches.
    pub(crate) tracked: Vec<String>,
}

impl Filter {
    pub(crate) fn is_tracked(&self, path: &str) -> bool {
        self.tracked.binary_search_by(|t| t.as_str().cmp(path)).is_ok()
    }

    pub(crate) fn has_tracked_below(&self, dir: &str) -> bool {
        let prefix = format!("{dir}/");
        let start = self.tracked.partition_point(|t| t.as_str() < prefix.as_str());
        self.tracked.get(start).is_some_and(|t| t.starts_with(&prefix))
    }
}

#[derive(Default)]
pub(crate) struct Walked {
    pub(crate) files: Vec<(String, Stat)>,
    pub(crate) skipped: Vec<String>,
    /// Directories below the root that could not be listed, with a trailing `/`, and why.
    pub(crate) unreadable: Vec<(String, String)>,
}

struct Queue {
    jobs: Vec<Job>,
    busy: usize,
    error: Option<io::Error>,
}

/// Lists every file below `root`, in no particular order.
pub(crate) fn walk(root: &Path, options: Options, counts: Option<&Counts>) -> io::Result<Walked> {
    let mut chain = Vec::new();
    if options.ignore_files {
        let exclude = Rules::read(&root.join(".git/info/exclude"));
        if !exclude.is_empty() {
            chain.push((0, Arc::new(exclude)));
        }
    }
    let tracked =
        if options.ignore_files { crate::git::tracked_paths(root).unwrap_or_default() } else { Vec::new() };
    let filter = Filter { tracked };
    let first = Job { dir: root.to_owned(), prefix: String::new(), chain: Arc::new(chain), excluded: false };
    let mut walked = Walked::default();
    let mut jobs = vec![first];
    let mut visited = 0;
    while visited < ALONE || options.threads <= 1 {
        let Some(job) = jobs.pop() else { return Ok(walked) };
        let mut found = Vec::new();
        visit(&job, &filter, options, &mut walked, &mut found)?;
        if let Some(counts) = counts {
            counts.listed.store(walked.files.len(), Ordering::Relaxed);
        }
        jobs.extend(found);
        visited += 1;
    }
    if jobs.is_empty() {
        return Ok(walked);
    }
    let shared = (Mutex::new(Queue { jobs, busy: 0, error: None }), Condvar::new(), AtomicUsize::new(0));
    let results: Vec<io::Result<Walked>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..options.threads.max(1))
            .map(|_| scope.spawn(|| worker(&shared, &filter, options, counts)))
            .collect();
        handles.into_iter().map(|h| h.join().expect("walker threads do not panic")).collect()
    });
    for result in results {
        let part = result?;
        walked.files.extend(part.files);
        walked.skipped.extend(part.skipped);
        walked.unreadable.extend(part.unreadable);
    }
    if let Some(error) = shared.0.into_inner().expect("queue lock").error {
        return Err(error);
    }
    Ok(walked)
}

fn worker(
    shared: &(Mutex<Queue>, Condvar, AtomicUsize),
    filter: &Filter,
    options: Options,
    counts: Option<&Counts>,
) -> io::Result<Walked> {
    let (lock, ready, idle) = shared;
    let mut out = Walked::default();
    // Directories found are walked by the thread that found them, depth first, without the
    // lock; they go to the shared queue only while other threads wait for work. A tree of
    // many small directories otherwise passes every directory through the lock and wakes a
    // thread for each.
    let mut local: Vec<Job> = Vec::new();
    loop {
        if local.is_empty() {
            let mut queue = lock.lock().expect("queue lock");
            loop {
                if queue.error.is_some() {
                    return Ok(out);
                }
                if let Some(job) = queue.jobs.pop() {
                    queue.busy += 1;
                    local.push(job);
                    break;
                }
                if queue.busy == 0 {
                    ready.notify_all();
                    return Ok(out);
                }
                idle.fetch_add(1, Ordering::Relaxed);
                queue = ready.wait(queue).expect("queue lock");
                idle.fetch_sub(1, Ordering::Relaxed);
            }
        }
        let job = local.pop().expect("a job was taken");
        let before = out.files.len();
        let result = visit(&job, filter, options, &mut out, &mut local);
        if let Some(counts) = counts {
            counts.listed.fetch_add(out.files.len() - before, Ordering::Relaxed);
        }
        if let Err(error) = result {
            let mut queue = lock.lock().expect("queue lock");
            queue.error.get_or_insert(error);
            drop(queue);
            ready.notify_all();
            return Ok(out);
        }
        if local.len() > 1 && idle.load(Ordering::Relaxed) > 0 {
            // Hand all but one to the threads that wait.
            let shared_jobs: Vec<Job> = local.drain(1..).collect();
            let woken = shared_jobs.len();
            lock.lock().expect("queue lock").jobs.extend(shared_jobs);
            for _ in 0..woken {
                ready.notify_one();
            }
        }
        if local.is_empty() {
            let mut queue = lock.lock().expect("queue lock");
            queue.busy -= 1;
            let finished = queue.busy == 0 && queue.jobs.is_empty();
            drop(queue);
            if finished {
                ready.notify_all();
            }
        }
    }
}

fn visit(
    job: &Job,
    filter: &Filter,
    options: Options,
    out: &mut Walked,
    found: &mut Vec<Job>,
) -> io::Result<()> {
    let entries = match fs::read_dir(&job.dir).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
        Ok(entries) => entries,
        // A directory removed while we walk is simply not there.
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        // The root must be readable; a directory below it that is not (another user's, one
        // the system protects, one a sync client holds) is left out with what is below it.
        Err(error) if !job.prefix.is_empty() => {
            out.unreadable.push((job.prefix.clone(), error.to_string()));
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    // Rules of this directory apply to its own entries, so they are read first, and only if
    // the listing shows the file exists.
    let mut chain = Arc::clone(&job.chain);
    if options.ignore_files && entries.iter().any(|e| e.file_name() == ".gitignore") {
        let rules = Rules::read(&job.dir.join(".gitignore"));
        if !rules.is_empty() {
            let mut extended = (*chain).clone();
            extended.push((job.prefix.len(), Arc::new(rules)));
            chain = Arc::new(extended);
        }
    }
    for item in entries {
        let name = item.file_name();
        let Some(name) = name.to_str() else {
            out.skipped.push(format!("{}{}", job.prefix, name.to_string_lossy()));
            continue;
        };
        let kind = item.file_type()?;
        let path = format!("{}{name}", job.prefix);
        if kind.is_dir() {
            if name == ".git" {
                continue;
            }
            let excluded = job.excluded || ignored(&chain, &path, true);
            if !excluded || filter.has_tracked_below(&path) {
                found.push(Job {
                    dir: item.path(),
                    prefix: format!("{path}/"),
                    chain: Arc::clone(&chain),
                    excluded,
                });
            }
        } else if kind.is_file()
            && (filter.is_tracked(&path) || (!job.excluded && !ignored(&chain, &path, false)))
        {
            match item.metadata() {
                Ok(meta) => out.files.push((path, stat_of(&meta))),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(())
}

pub(crate) fn ignored(chain: &[(usize, Arc<Rules>)], path: &str, is_dir: bool) -> bool {
    for (base, rules) in chain.iter().rev() {
        match rules.check(&path[*base..], is_dir) {
            Verdict::Ignored => return true,
            Verdict::Included => return false,
            Verdict::Unmatched => {}
        }
    }
    false
}

/// What reading a file for its fingerprint gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hash {
    Content(Fingerprint),
    /// Removed since it was listed.
    Gone,
    /// There, but it could not be read: no permission, or another program holds it locked.
    Unreadable,
}

impl Hash {
    pub(crate) fn of(path: &Path) -> Self {
        match fingerprint_file(path) {
            Ok(fp) => Self::Content(fp),
            Err(error) if error.kind() == ErrorKind::NotFound => Self::Gone,
            Err(_) => Self::Unreadable,
        }
    }
}

/// Results of one hashing thread: positions in the input and what reading them gave.
type Hashed = Vec<(usize, Hash)>;

/// Fingerprints the given files in parallel. A file that cannot be read does not end the
/// refresh: it is reported as [`Hash::Unreadable`], and its reader decides what that means.
pub(crate) fn fingerprint_all(
    root: &Path,
    paths: &[&str],
    threads: usize,
    counts: Option<&Counts>,
) -> Vec<Hash> {
    if let Some(counts) = counts {
        counts.start_reading(paths.len());
    }
    if paths.len() <= 1 || threads <= 1 {
        // Not worth a thread.
        return paths
            .iter()
            .map(|path| {
                if let Some(counts) = counts {
                    counts.read.fetch_add(1, Ordering::Relaxed);
                }
                Hash::of(&root.join(path))
            })
            .collect();
    }
    // The files are handed out by a counter of this call. The counts may be shared with
    // another refresh that runs at the same time, such as one of another command of the
    // same process; handing out files from them would let it take files of this one, which
    // then were never read and looked removed.
    let next = AtomicUsize::new(0);
    let parts: Vec<Hashed> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads.clamp(1, paths.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(i) else { return done };
                        if let Some(counts) = counts {
                            counts.read.fetch_add(1, Ordering::Relaxed);
                        }
                        done.push((i, Hash::of(&root.join(path))));
                    }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("hashing threads do not panic")).collect()
    });
    let mut out = vec![Hash::Gone; paths.len()];
    for part in parts {
        for (i, hash) in part {
            out[i] = hash;
        }
    }
    out
}
