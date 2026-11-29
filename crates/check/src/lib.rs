//! Checking a tree: which files, which rules, what is cached, and the report.
//!
//! For every file, the configuration decides which rules run. The analysis of a file is
//! stored in the cache under a fingerprint of everything it depends on: the content, the
//! language pack, the tool and the rules with their versions, levels and parameters. A file
//! whose inputs are unchanged is therefore never parsed again, on this machine or, with a
//! shared cache, on any other. Suppressions are applied after the cache, because whether
//! they have expired depends on the date.
//!
//! A pack may have an [`Environment`], which gives its rules a view of a file beyond its
//! text, such as the translation unit of a C file. For a file it covers, the file is read
//! and the view made before the cache is asked, and the view's fingerprint is part of the
//! key; the keys of other files are unchanged.
//!
//! An [`Overlay`] brings rules that run on files whatever their language. On a file of a
//! language pack they run in the same analysis as the pack's rules, on the text and tree
//! read once, and their selection is part of the file's cache key; a file no rule of an
//! overlay runs on keeps the key it had without overlays. Files only an overlay handles are
//! read with its plain pack, and skipped rather than reported when they are not text.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, mpsc};
use std::thread;

use tx0_config::{Catalog, Config, Effective, ParamValue, RuleInfo, resolve, resolve_key};
use tx0_diagnostics::Finding;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;
use tx0_rule::{
    Analysis, Environment, EnvironmentFor, FileReport, LanguagePack, Overlay, Plan as Dispatch, Rule, View,
    analyze_planned, finish,
};
use tx0_store::Cache;

mod encode;
mod project;

pub use project::SecondPhase;
#[cfg(test)]
mod tests;

/// The installed language packs and the catalog of their rules.
#[derive(Debug)]
pub struct Checker {
    packs: Vec<LanguagePack>,
    /// Rules for files whatever their language, run besides the files' language packs.
    overlays: Vec<Overlay>,
    /// For each pack, then each overlay, its rules by id, as positions in its list, and a
    /// catalog of its own rules: only the rules of a file's own pack and its overlays can
    /// run on it, so the configuration is decided for those alone. The position of a pack
    /// or overlay in this and the other lists by pack is its slot. Each is made the first
    /// time a file of its slot is checked: most runs check files of few languages.
    slots: Vec<OnceLock<Slot>>,
    /// How to make the environment of a tree, by the name of a pack's language.
    environments: Vec<(&'static str, EnvironmentFor)>,
    /// The catalog of all rules, made the first time it is asked for.
    catalog: OnceLock<Catalog>,
    /// Analyses of this process, by cache key, for long-running servers, which check the
    /// same files again and again; this spares them reading and decoding them from the store
    /// each time. A one-shot run keeps none.
    memory: Option<Memory>,
    /// Summaries and outcomes of the second phase, see [`project`].
    project: project::Memory,
}

/// The rules of a pack that run on a file, by their position in the pack, with their
/// configuration and their part of the cache key.
struct Selection {
    rules: Vec<(usize, Effective)>,
    key: Fingerprint,
    /// Which of the rules can find something in a file, by what is in it.
    dispatch: Arc<Dispatch>,
    /// The dispatch of these rules followed by those of overlays, by the overlays and their
    /// selections. Most files of a check share one such list, so it is made once rather
    /// than for each file.
    with_overlays: Mutex<Vec<(Overlays, Arc<Dispatch>)>>,
}

impl Selection {
    fn rules<'p>(
        &'p self,
        rules: &'p [Box<dyn Rule>],
    ) -> impl Iterator<Item = (&'p dyn Rule, &'p Effective)> {
        self.rules.iter().map(|(i, e)| (rules[*i].as_ref(), e))
    }
}

/// The overlays that run on a file, by position, with the selections of their rules.
type Overlays = Vec<(usize, Arc<Selection>)>;

/// The rules of one pack or overlay by id, as positions in its list, and their catalog.
#[derive(Debug)]
struct Slot {
    index: HashMap<String, usize>,
    catalog: Catalog,
}

/// The rules that run on a file and their configuration, as part of its cache key.
#[derive(Clone, Copy)]
struct RulesKey {
    /// The rules of the language pack.
    pack: Fingerprint,
    /// The rules of the overlays, if any run; without, the key is the one of a checker
    /// without overlays.
    overlays: Option<Fingerprint>,
}

/// What runs on one file: the rules of its language pack, if it has one, and those of the
/// overlays that handle it.
struct Plan<'c> {
    /// The language pack, or for a file no language pack handles the plain pack of its first
    /// overlay. It parses the file and reads its comments.
    pack: &'c LanguagePack,
    /// The slot of the language pack, if the file has one.
    language: Option<usize>,
    /// The rules of the language pack, if any run.
    selection: Option<Arc<Selection>>,
    /// The overlays with rules that run, by position, with those rules.
    overlays: Overlays,
}

impl Plan<'_> {
    /// The rules of the language pack.
    fn pack_rules(&self) -> Vec<(&dyn Rule, &Effective)> {
        self.selection.as_ref().map(|s| s.rules(&self.pack.rules).collect()).unwrap_or_default()
    }

    /// Which of `rules`, as [`Plan::rules`] gives them, can find something in a file: the
    /// language pack's made once per selection when no overlay adds rules.
    fn dispatch(&self, rules: &[(&dyn Rule, &Effective)]) -> Arc<Dispatch> {
        // The selection whose rules come first keeps the dispatch of the whole list.
        let (first, rest) = match (&self.selection, self.overlays.split_first()) {
            (Some(selection), _) => (selection, &self.overlays[..]),
            (None, Some(((_, selection), rest))) => (selection, rest),
            (None, None) => return Arc::new(Dispatch::new(rules)),
        };
        if rest.is_empty() {
            return Arc::clone(&first.dispatch);
        }
        let same = |known: &[(usize, Arc<Selection>)]| {
            known.len() == rest.len()
                && known.iter().zip(rest).all(|((a, x), (b, y))| a == b && Arc::ptr_eq(x, y))
        };
        let mut made = first.with_overlays.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, dispatch)) = made.iter().find(|(known, _)| same(known)) {
            return Arc::clone(dispatch);
        }
        let dispatch = Arc::new(Dispatch::new(rules));
        made.push((rest.to_vec(), Arc::clone(&dispatch)));
        dispatch
    }

    /// All rules that run: the language pack's first, so that the facts of their project
    /// files keep their positions, then the overlays'.
    fn rules<'s>(&'s self, checker: &'s Checker) -> Vec<(&'s dyn Rule, &'s Effective)> {
        let mut rules = self.pack_rules();
        for (at, selection) in &self.overlays {
            rules.extend(selection.rules(&checker.overlays[*at].rules));
        }
        rules
    }

    /// The part of the cache key for the rules.
    fn key(&self, checker: &Checker) -> RulesKey {
        RulesKey {
            pack: self.selection.as_ref().map_or_else(|| rules_key(&[]), |s| s.key),
            overlays: self.overlays_key(checker),
        }
    }

    /// Whether the summary of the file for the second phase is extracted: only for a
    /// language pack that extracts summaries and has rules for the file.
    fn summarizes(&self) -> bool {
        self.language.is_some() && self.selection.is_some() && self.pack.summarize.is_some()
    }

    /// What the second phase needs of the file, if its pack extracts summaries.
    fn project_input(
        &self,
        content: Fingerprint,
        summary: Option<Arc<tx0_project::Summary>>,
    ) -> Option<project::Input> {
        let selection = self.selection.as_ref().filter(|_| self.summarizes())?;
        Some(project::Input {
            pack: self.language.unwrap_or(0),
            content,
            summary,
            rules: selection
                .rules
                .iter()
                .filter(|(i, _)| self.pack.rules[*i].project().is_some())
                .cloned()
                .collect(),
        })
    }

    /// The part of the cache key for the overlays, or `None` when none runs, so that the
    /// keys of such files are the ones they had without overlays.
    fn overlays_key(&self, checker: &Checker) -> Option<Fingerprint> {
        if self.overlays.is_empty() {
            return None;
        }
        let mut hasher = StableHasher::new(encode::DOMAIN);
        hasher.write(&self.overlays.len());
        for (at, selection) in &self.overlays {
            let overlay = &checker.overlays[*at];
            hasher.write(overlay.name);
            hasher.write(&overlay.version);
            hasher.write(&selection.key);
        }
        Some(hasher.finish())
    }

    /// Whether the file is worth a mention when it is not text: only when its language pack
    /// has rules for it. Overlays take files by name, which binary files can share.
    fn reports_unreadable(&self) -> bool {
        self.selection.is_some()
    }
}

/// The selections of one check: for each pack, by the parts of the configuration that apply
/// to a path, as [`resolve_key`] gives them. Most files of a project share these, so each
/// selection is made once per check rather than once per file.
type Selections = Vec<Mutex<HashMap<Vec<bool>, Arc<Selection>>>>;

/// The environments of the packs for one check, each made the first time a file of its
/// pack needs it: most checks have files of few languages.
type Environments = Vec<OnceLock<Option<Box<dyn Environment>>>>;

/// What the files of one check share: the selections of rules, the environments of the
/// packs, the project files read so far and how many files each pack alone handles.
#[derive(Clone, Copy)]
struct Run<'r> {
    selections: &'r Selections,
    environments: &'r Environments,
    projects: &'r ProjectFiles,
    shares: &'r [usize],
}

/// Recently used analyses within a budget of bytes, in two generations: new and used ones go
/// into the current one, and when it holds half the budget, it becomes the previous one and
/// the previous one is dropped. What is used keeps moving into the current generation.
#[derive(Debug)]
struct Memory {
    budget: usize,
    generations: Mutex<Generations>,
}

#[derive(Debug, Default)]
struct Generations {
    current: HashMap<Fingerprint, (Analysis, usize)>,
    previous: HashMap<Fingerprint, (Analysis, usize)>,
    bytes: usize,
}

impl Memory {
    fn get(&self, key: Fingerprint) -> Option<Analysis> {
        let mut g = self.generations.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((analysis, _)) = g.current.get(&key) {
            return Some(analysis.clone());
        }
        let (analysis, weight) = g.previous.remove(&key)?;
        let copy = analysis.clone();
        self.insert_locked(&mut g, key, analysis, weight);
        Some(copy)
    }

    fn insert(&self, key: Fingerprint, analysis: Analysis, weight: usize) {
        let mut g = self.generations.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.insert_locked(&mut g, key, analysis, weight);
    }

    fn insert_locked(&self, g: &mut Generations, key: Fingerprint, analysis: Analysis, weight: usize) {
        if weight > self.budget / 2 {
            return;
        }
        if g.bytes + weight > self.budget / 2 {
            g.previous = mem::take(&mut g.current);
            g.bytes = 0;
        }
        g.bytes += weight;
        g.current.insert(key, (analysis, weight));
    }
}

/// Encoded analyses on their way to the thread that writes the cache.
type Sink = mpsc::SyncSender<(Fingerprint, Vec<u8>)>;

/// Encoded analyses that may wait for the writing thread before checking threads wait too.
const WRITE_QUEUE: usize = 4096;

/// Files at least this large count against [`LARGE_FILES_AT_ONCE`].
const LARGE_FILE: u64 = 128 << 10;

/// The bytes of large files analysed at the same time, at most, unless one file alone is
/// larger. A file takes several times its size in memory while it is analysed, so a tree
/// with many large files, such as generated register headers, would otherwise have one in
/// every thread at once.
const LARGE_FILES_AT_ONCE: u64 = 16 << 20;

/// Hands out the files of a check: the largest first, so that no thread is still busy with
/// a large file when the others have run out of work, but no more large files at once than
/// [`LARGE_FILES_AT_ONCE`] allows. A thread that would exceed it takes the smallest file
/// left instead, and waits only when nothing but large files is left.
struct Schedule<'a> {
    files: &'a [Entry],
    /// Positions in `files`, largest first.
    order: Vec<usize>,
    window: Mutex<Window>,
    released: Condvar,
}

/// The files of [`Schedule::order`] not handed out yet, `front..back`, and the bytes of the
/// large files being analysed.
struct Window {
    front: usize,
    back: usize,
    large: u64,
}

/// A file handed out by a [`Schedule`]; its bytes count against the budget until dropped.
struct Claim<'s> {
    index: usize,
    large: u64,
    schedule: &'s Schedule<'s>,
}

impl<'a> Schedule<'a> {
    fn new(files: &'a [Entry]) -> Self {
        let mut order: Vec<usize> = (0..files.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(files[i].stat.size));
        let window = Window { front: 0, back: order.len(), large: 0 };
        Self { files, order, window: Mutex::new(window), released: Condvar::new() }
    }

    fn next(&self) -> Option<Claim<'_>> {
        let mut window = self.window.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if window.front == window.back {
                return None;
            }
            let first = self.order[window.front];
            let size = self.files[first].stat.size;
            if size < LARGE_FILE {
                window.front += 1;
                return Some(Claim { index: first, large: 0, schedule: self });
            }
            if window.large == 0 || window.large + size <= LARGE_FILES_AT_ONCE {
                window.front += 1;
                window.large += size;
                return Some(Claim { index: first, large: size, schedule: self });
            }
            let last = self.order[window.back - 1];
            if self.files[last].stat.size < LARGE_FILE {
                window.back -= 1;
                return Some(Claim { index: last, large: 0, schedule: self });
            }
            window = self.released.wait(window).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        if self.large > 0 {
            let mut window = self.schedule.window.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            window.large -= self.large;
            drop(window);
            self.schedule.released.notify_all();
        }
    }
}

/// An estimate of the memory an analysis takes, from the size of its encoding.
fn weight(encoded_len: usize) -> usize {
    256 + encoded_len * 4
}

/// What to check and how.
#[derive(Debug)]
pub struct Request<'a> {
    pub root: &'a Path,
    pub files: &'a [Entry],
    pub config: &'a Config,
    pub cache: Option<&'a Cache>,
    pub today: Date,
    pub threads: usize,
    /// Identifies the build of the tool: its version and a fingerprint of the sources it was
    /// built from. It is part of every cache key, so a rebuilt tool never reuses the results
    /// of another build, even where a rule changed without a new version.
    pub build: &'a str,
    /// Whether to measure the files analyzed (lines, complexity, the tokens for duplicated
    /// code) and cache the measures beside the analyses. Measuring costs a walk of every
    /// tree; it pays only when the same run needs the measures, as when duplicated code is
    /// reported. Commands that need them later measure what the cache lacks.
    pub measures: bool,
}

/// The outcome of a check. Findings are sorted by path, position and rule.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// Problems with suppression comments.
    pub problems: Vec<Finding>,
    /// Files that some rule looked at.
    pub checked: usize,
    /// Of those, files whose analysis came from the cache.
    pub cached: usize,
    pub suppressed: usize,
    /// Files that are not valid UTF-8 and were not checked.
    pub unreadable: Vec<String>,
    /// Files with syntax errors, whose findings may be incomplete.
    pub with_syntax_errors: Vec<String>,
    /// For each checked file, the fingerprint of the content its findings were made from.
    /// The file may have changed since; spans apply only to a text with this fingerprint.
    pub contents: BTreeMap<String, Fingerprint>,
    /// For each checked file with findings, the positions its analysis recorded of the offsets
    /// they point at (see [`tx0_rule::Analysis::positions`]). Findings of the second phase may
    /// point elsewhere.
    pub positions: HashMap<String, Vec<(u32, tx0_diagnostics::Position)>>,
    /// What the second phase did.
    pub second_phase: SecondPhase,
    /// What the environments of the packs had to say about the check, see
    /// [`Environment::notes`].
    pub notes: Vec<String>,
}

/// The step a check is in, for a display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    /// Nothing is known yet.
    Starting,
    /// The tree is listed and changed files are read; [`Progress::scan`] counts.
    Scanning,
    /// Files are analysed; [`Progress::total`] and [`Progress::done`] count, and
    /// [`Progress::bytes`] counts their sizes.
    Analysing,
    /// The summaries for the rules that look across files are gathered; [`Progress::step`]
    /// counts the files.
    Summaries,
    /// The summaries are linked into one view of the project.
    Linking,
    /// Rules that look across files run; [`Progress::step`] counts the files.
    CrossFile,
    /// Duplicated code is searched for.
    Duplicates,
    /// The findings are sorted, placed and selected.
    Report,
    /// Something outside the check, named by the display.
    Other,
}

impl Phase {
    const ALL: [Self; 9] = [
        Self::Starting,
        Self::Scanning,
        Self::Analysing,
        Self::Summaries,
        Self::Linking,
        Self::CrossFile,
        Self::Duplicates,
        Self::Report,
        Self::Other,
    ];
}

/// How far a check has come, counted by the checking threads and read by any other.
///
/// The threads count in batches of their own and add them here now and then, so counting
/// costs a few atomic additions per thread and second, and the counts may trail the work
/// by a few files until the check ends. A check without a `Progress` counts nothing.
#[derive(Debug, Default)]
pub struct Progress {
    total: AtomicUsize,
    /// Files a run that checks in parts will check in all, when it says so up front.
    planned: AtomicUsize,
    done: AtomicUsize,
    cached: AtomicUsize,
    /// Bytes of the files given and done, which tell the time left better than files do:
    /// files are checked largest first.
    bytes_total: AtomicU64,
    bytes_done: AtomicU64,
    phase: AtomicU8,
    step_done: AtomicUsize,
    step_total: AtomicUsize,
    /// What the refresh of the index has done.
    scan: tx0_index::Counts,
    /// A file that has been analysed for a while, which the display names.
    slow: Mutex<Option<String>>,
}

impl Progress {
    /// The files given to the checks that counted here.
    #[must_use]
    pub fn total(&self) -> usize {
        self.total.load(Ordering::Relaxed).max(self.planned.load(Ordering::Relaxed))
    }

    /// Says up front how many files a run that checks in parts will check, so that the total
    /// is known from the start.
    pub fn plan(&self, files: usize) {
        self.planned.store(files, Ordering::Relaxed);
    }

    /// Adds `files` to the total, for work that is counted outside a check.
    pub fn add_total(&self, files: usize) {
        self.total.fetch_add(files, Ordering::Relaxed);
    }

    /// Adds `files` done, `cached` of them from the cache.
    pub fn add_done(&self, files: usize, cached: usize) {
        self.done.fetch_add(files, Ordering::Relaxed);
        self.cached.fetch_add(cached, Ordering::Relaxed);
    }

    /// Bytes of the files done and given.
    #[must_use]
    pub fn bytes(&self) -> (u64, u64) {
        let total = self.bytes_total.load(Ordering::Relaxed);
        (self.bytes_done.load(Ordering::Relaxed).min(total), total)
    }

    /// Adds bytes given and done, for work that is counted outside a check.
    pub fn add_bytes(&self, done: u64, total: u64) {
        self.bytes_done.fetch_add(done, Ordering::Relaxed);
        self.bytes_total.fetch_add(total, Ordering::Relaxed);
    }

    /// The files done, checked or not.
    #[must_use]
    pub fn done(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }

    /// Of those, the files whose analysis came from the cache.
    #[must_use]
    pub fn cached(&self) -> usize {
        self.cached.load(Ordering::Relaxed)
    }

    /// Starts counting anew, for the next check of a process that checks again and again.
    pub fn reset(&self) {
        self.total.store(0, Ordering::Relaxed);
        self.planned.store(0, Ordering::Relaxed);
        self.done.store(0, Ordering::Relaxed);
        self.cached.store(0, Ordering::Relaxed);
        self.bytes_total.store(0, Ordering::Relaxed);
        self.bytes_done.store(0, Ordering::Relaxed);
        self.set_phase(Phase::Starting);
    }

    /// The current phase.
    #[must_use]
    pub fn phase(&self) -> Phase {
        Phase::ALL.get(usize::from(self.phase.load(Ordering::Relaxed))).copied().unwrap_or(Phase::Other)
    }

    /// Enters `phase`, whose own count starts empty.
    pub fn set_phase(&self, phase: Phase) {
        self.step_done.store(0, Ordering::Relaxed);
        self.step_total.store(0, Ordering::Relaxed);
        self.phase.store(phase as u8, Ordering::Relaxed);
    }

    /// The count of the current phase: done and of how many, with 0 for not known.
    #[must_use]
    pub fn step(&self) -> (usize, usize) {
        let total = self.step_total.load(Ordering::Relaxed);
        let done = self.step_done.load(Ordering::Relaxed);
        (if total > 0 { done.min(total) } else { done }, total)
    }

    /// Sets how many items the current phase has.
    pub fn set_step_total(&self, total: usize) {
        self.step_total.store(total, Ordering::Relaxed);
    }

    /// Adds `n` items done in the current phase.
    pub fn add_step(&self, n: usize) {
        self.step_done.fetch_add(n, Ordering::Relaxed);
    }

    /// The counts of the refresh of the index, which it is given to count in.
    #[must_use]
    pub fn scan(&self) -> &tx0_index::Counts {
        &self.scan
    }

    /// A file that has been analysed for more than [`SLOW`], if one is.
    #[must_use]
    pub fn slow_file(&self) -> Option<String> {
        self.slow.lock().ok()?.clone()
    }

    fn set_slow(&self, path: Option<&str>) {
        if let Ok(mut slow) = self.slow.lock()
            && slow.as_deref() != path
        {
            *slow = path.map(str::to_owned);
        }
    }
}

/// How long a file is analysed before the display names it.
pub const SLOW: std::time::Duration = std::time::Duration::from_secs(1);

/// The file each checking thread is analysing, as its position plus one (0 for none), each
/// slot on a cache line of its own so that threads do not slow each other down.
#[repr(align(128))]
#[derive(Default)]
struct Busy(AtomicUsize);

/// Tells [`watch_slow`] to stop when dropped.
struct StopOnDrop<'s>(&'s (Mutex<bool>, Condvar));

impl Drop for StopOnDrop<'_> {
    fn drop(&mut self) {
        let (lock, wake) = self.0;
        *lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        wake.notify_all();
    }
}

/// Watches the slots of the checking threads until `stop` is set, and names in `progress` a
/// file that one of them has been at for longer than [`SLOW`]. It looks a few times a
/// second, so the threads only store a number per file.
fn watch_slow(progress: &Progress, busy: &[Busy], files: &[Entry], stop: &(Mutex<bool>, std::sync::Condvar)) {
    const LOOK: std::time::Duration = std::time::Duration::from_millis(200);
    let mut seen: Vec<(usize, std::time::Instant)> = vec![(0, std::time::Instant::now()); busy.len()];
    let (lock, wake) = stop;
    let mut stopped = lock.lock().expect("stop lock");
    while !*stopped {
        stopped = wake.wait_timeout(stopped, LOOK).expect("stop lock").0;
        let now = std::time::Instant::now();
        let mut slowest: Option<(usize, std::time::Instant)> = None;
        for (slot, (file, since)) in busy.iter().zip(&mut seen) {
            let current = slot.0.load(Ordering::Relaxed);
            if current != *file {
                *file = current;
                *since = now;
            }
            if current != 0 && now - *since >= SLOW && slowest.is_none_or(|(_, s)| *since < s) {
                slowest = Some((current, *since));
            }
        }
        progress.set_slow(slowest.and_then(|(i, _)| files.get(i - 1)).map(|e| e.path.as_str()));
    }
    progress.set_slow(None);
}

/// The counts of one thread that are not yet added to the [`Progress`].
#[derive(Default)]
struct Counts {
    done: usize,
    cached: usize,
    bytes: u64,
}

impl Counts {
    /// Files a thread counts before it adds them to the shared counts.
    const BATCH: usize = 32;

    fn add(&mut self, cached: bool, bytes: u64, progress: Option<&Progress>) {
        self.done += 1;
        self.cached += usize::from(cached);
        self.bytes += bytes;
        if self.done == Self::BATCH {
            self.flush(progress);
        }
    }

    fn flush(&mut self, progress: Option<&Progress>) {
        if let Some(progress) = progress.filter(|_| self.done > 0) {
            progress.add_done(self.done, self.cached);
            progress.add_bytes(self.bytes, 0);
        }
        *self = Self::default();
    }
}

struct FileOutcome {
    path: String,
    cached: bool,
    unreadable: bool,
    analysis: Option<Analysis>,
    /// The fingerprint of the content that was analysed.
    content: Fingerprint,
    /// For files of packs with rules of the second phase.
    project: Option<project::Input>,
    /// The key and weight under which to keep the analysis in memory, if it is kept.
    remember: Option<(Fingerprint, usize)>,
}

impl Checker {
    #[must_use]
    pub fn new(packs: Vec<LanguagePack>) -> Self {
        let mut checker = Self {
            packs,
            overlays: Vec::new(),
            slots: Vec::new(),
            environments: Vec::new(),
            catalog: OnceLock::new(),
            memory: None,
            project: project::Memory::default(),
        };
        checker.index_rules();
        checker
    }

    /// Adds an overlay, whose rules run on the files it handles besides their language packs.
    #[must_use]
    pub fn with_overlay(mut self, overlay: Overlay) -> Self {
        self.overlays.push(overlay);
        self.index_rules();
        self
    }

    /// Forgets the catalogs and indexes of the rules, which are made again when needed.
    fn index_rules(&mut self) {
        self.slots = (0..self.packs.len() + self.overlays.len()).map(|_| OnceLock::new()).collect();
        self.catalog = OnceLock::new();
    }

    /// The index and catalog of the rules of the pack or overlay in `slot`.
    fn slot(&self, slot: usize) -> &Slot {
        self.slots[slot].get_or_init(|| {
            let rules = self.rules_at(slot);
            let mut catalog = Catalog::new();
            for rule in rules {
                catalog.add_rule(rule.info().clone());
            }
            // The presets select among all rules, so each slot knows them all.
            catalog.add_builtin_presets();
            let index = rules.iter().enumerate().map(|(i, rule)| (rule.info().id.clone(), i)).collect();
            Slot { index, catalog }
        })
    }

    /// The rules of the pack or overlay in `slot`.
    fn rules_at(&self, slot: usize) -> &[Box<dyn Rule>] {
        match self.packs.get(slot) {
            Some(pack) => &pack.rules[..],
            None => &self.overlays[slot - self.packs.len()].rules[..],
        }
    }

    /// What runs on `path`, a file of `size` bytes, with the selection of each slot from
    /// `select`, or `None` if no rule does. `language` is the language pack that checks
    /// `path`, if any (see [`Checker::pack_at`]).
    fn plan(
        &self,
        path: &str,
        size: u64,
        language: Option<usize>,
        select: impl Fn(usize) -> Arc<Selection>,
    ) -> Option<Plan<'_>> {
        let selection = language.map(&select).filter(|s| !s.rules.is_empty());
        let overlays: Vec<(usize, Arc<Selection>)> = (0..self.overlays.len())
            .filter(|&at| (self.overlays[at].handles)(path))
            .filter(|&at| language.is_some() || size <= self.overlays[at].largest)
            .map(|at| (at, select(self.packs.len() + at)))
            .filter(|(_, s)| !s.rules.is_empty())
            .collect();
        let pack = match (language, overlays.first()) {
            (_, None) if selection.is_none() => return None,
            (Some(at), _) => &self.packs[at],
            (None, Some((at, _))) => &self.overlays[*at].plain,
            (None, None) => return None,
        };
        Some(Plan { pack, language, selection, overlays })
    }

    /// A checker that keeps analyses in memory, up to about `budget` bytes, for a server
    /// that checks the same files again and again.
    #[must_use]
    pub fn with_memory(packs: Vec<LanguagePack>, budget: usize) -> Self {
        Self { memory: Some(Memory { budget, generations: Mutex::default() }), ..Self::new(packs) }
    }

    /// Gives the pack of a language an environment, made for each check from the root of
    /// the tree.
    #[must_use]
    pub fn with_environment(mut self, language: &'static str, make: EnvironmentFor) -> Self {
        self.environments.push((language, make));
        self
    }

    /// The environment of the pack `at` for a tree, if the pack has one.
    fn environment(&self, at: usize, root: &Path) -> Option<Box<dyn Environment>> {
        let name = self.packs[at].language.name;
        let (_, make) = self.environments.iter().find(|(language, _)| *language == name)?;
        make(root)
    }

    /// The environment of the pack `at` for the tree of a check, made on first use.
    fn environment_in<'e>(
        &self,
        environments: &'e Environments,
        at: usize,
        root: &Path,
    ) -> Option<&'e dyn Environment> {
        environments[at].get_or_init(|| self.environment(at, root)).as_deref()
    }

    /// What the checker knows of the rule `id`. The rules of the packs that ran are looked
    /// at first, so that a check does not make the rules of every pack to describe its
    /// findings.
    #[must_use]
    pub fn rule(&self, id: &str) -> Option<&RuleInfo> {
        if let Some(catalog) = self.catalog.get() {
            return catalog.rule(id);
        }
        let made = (0..self.slots.len()).filter(|&slot| self.rules_made(slot));
        for slot in made {
            if let Some(info) = self.slot(slot).catalog.rule(id) {
                return Some(info);
            }
        }
        self.catalog().rule(id)
    }

    /// Whether the rules of the pack or overlay in `slot` have been made.
    fn rules_made(&self, slot: usize) -> bool {
        match self.packs.get(slot) {
            Some(pack) => pack.rules.are_made(),
            None => self.overlays[slot - self.packs.len()].rules.are_made(),
        }
    }

    #[must_use]
    pub fn catalog(&self) -> &Catalog {
        self.catalog.get_or_init(|| {
            let mut catalog = Catalog::new();
            let rules =
                self.packs.iter().flat_map(|p| &p.rules).chain(self.overlays.iter().flat_map(|o| &o.rules));
            for rule in rules {
                catalog.add_rule(rule.info().clone());
            }
            catalog.add_builtin_presets();
            catalog
        })
    }

    #[must_use]
    pub fn packs(&self) -> &[LanguagePack] {
        &self.packs
    }

    /// The overlays, whose rules run on files whatever their language.
    #[must_use]
    pub fn overlays(&self) -> &[Overlay] {
        &self.overlays
    }

    /// Whether some rule of a language pack or an overlay may run on the file `path`.
    #[must_use]
    pub fn handles(&self, path: &str) -> bool {
        self.packs.iter().any(|p| p.handles(path)) || self.overlays.iter().any(|o| (o.handles)(path))
    }

    /// Whether the rule `id` belongs to the language pack of `path` or to an overlay that
    /// handles it, which it must to run there.
    #[must_use]
    pub fn may_run(&self, id: &str, path: &str) -> bool {
        let own = |rules: &[Box<dyn Rule>]| rules.iter().any(|r| r.info().id == id);
        self.packs.iter().find(|p| p.handles(path)).is_some_and(|p| own(&p.rules))
            || self.overlays.iter().any(|o| (o.handles)(path) && own(&o.rules))
    }

    /// The pack that reads the file `path`: its language pack, or for a file only an
    /// overlay handles, that overlay's plain pack.
    #[must_use]
    pub fn reader(&self, path: &str) -> Option<&LanguagePack> {
        self.packs
            .iter()
            .find(|p| p.handles(path))
            .or_else(|| self.overlays.iter().find(|o| (o.handles)(path)).map(|o| &o.plain))
    }

    /// The pack that checks a file: the first that handles its path, or, where the
    /// configuration names a dialect for the pack's language family, the pack of that
    /// dialect. A family is the part of a language name before `-`, so `[sql] dialect =
    /// "tsql"` makes the pack of `sql-tsql` check every file of the `sql` family.
    #[must_use]
    pub fn pack_for(&self, path: &str, config: &Config) -> Option<&LanguagePack> {
        self.pack_at(path, &[], config).map(|at| &self.packs[at])
    }

    /// [`Checker::pack_for`] by position, where several packs that handle a path, as the C
    /// and the C++ packs both handle `.h` headers, are decided by `shares`.
    fn pack_at(&self, path: &str, shares: &[usize], config: &Config) -> Option<usize> {
        let at = self.shared_pack(path, shares)?;
        let family = self.packs[at].language.name.split('-').next().unwrap_or_default();
        let chosen = config.dialects.get(family).and_then(|dialect| {
            let name = format!("{family}-{dialect}");
            self.packs.iter().position(|p| p.language.name == name)
        });
        Some(chosen.unwrap_or(at))
    }

    /// Checks the files of a request.
    ///
    /// # Panics
    ///
    /// If a rule panics.
    ///
    /// # Errors
    ///
    /// If a file cannot be read. Errors of the cache are not errors of the check: a cache
    /// that cannot be read or written only makes the check slower.
    pub fn check(&self, request: &Request<'_>) -> io::Result<Report> {
        self.check_with(request, None)
    }

    /// The one file of `request`, checked on this thread. Its one analysis to store waits in
    /// the queue until the check is done.
    fn check_alone(
        &self,
        request: &Request<'_>,
        run: &Run<'_>,
        progress: Option<&Progress>,
    ) -> io::Result<Vec<(usize, FileOutcome)>> {
        let (sink, received) = mpsc::sync_channel::<(Fingerprint, Vec<u8>)>(WRITE_QUEUE);
        let sink = request.cache.is_some().then_some(sink);
        let outcome = self.check_one(request, run, &request.files[0], sink.as_ref());
        drop(sink);
        if let Some(cache) = request.cache {
            for (key, encoded) in received.try_iter() {
                cache.offer(key, &encoded);
            }
        }
        let outcome = outcome?;
        let mut counts = Counts::default();
        if progress.is_some() {
            counts.add(outcome.as_ref().is_some_and(|o| o.cached), request.files[0].stat.size, progress);
            counts.flush(progress);
        }
        Ok(outcome.map(|o| vec![(0, o)]).unwrap_or_default())
    }

    /// [`Checker::check`], counting the files done in `progress` as it goes, for a display
    /// that reads the counts from another thread.
    ///
    /// # Panics
    ///
    /// If a rule panics.
    ///
    /// # Errors
    ///
    /// As [`Checker::check`].
    #[allow(
        clippy::too_many_lines,
        reason = "the one place that hands files to threads and gathers their outcomes"
    )]
    pub fn check_with(&self, request: &Request<'_>, progress: Option<&Progress>) -> io::Result<Report> {
        if let Some(progress) = progress {
            progress.add_total(request.files.len());
            progress.add_bytes(0, request.files.iter().map(|e| e.stat.size).sum());
            progress.set_phase(Phase::Analysing);
        }
        let projects = ProjectFiles::default();
        let shares = self.shares(request.files);
        let threads = request.threads.clamp(1, request.files.len().max(1));
        let selections: Selections = self.slots.iter().map(|_| Mutex::default()).collect();
        // The report is ordered by position again below.
        let schedule = Schedule::new(request.files);
        let environments: Environments = self.packs.iter().map(|_| OnceLock::new()).collect();
        let run = Run {
            selections: &selections,
            environments: &environments,
            projects: &projects,
            shares: &shares,
        };
        // One file, as a hook or an editor asks: checked on this thread, without starting
        // any, which costs more than the check on a busy machine.
        let inline =
            (threads == 1 && request.files.len() == 1).then(|| self.check_alone(request, &run, progress));
        // Only a check with a display says which file each thread is at.
        let busy: Vec<Busy> = if progress.is_some() && inline.is_none() {
            (0..threads).map(|_| Busy::default()).collect()
        } else {
            Vec::new()
        };
        let stop = (Mutex::new(false), Condvar::new());
        let parts: Vec<io::Result<Vec<(usize, FileOutcome)>>> = if let Some(part) = inline {
            vec![part]
        } else {
            thread::scope(|scope| {
                // The watcher of slow files is stopped however the checking threads end: a
                // scope waits for all its threads, also while a panic unwinds it.
                let _stop = StopOnDrop(&stop);
                if let Some(progress) = progress {
                    let (busy, stop) = (&busy, &stop);
                    scope.spawn(move || watch_slow(progress, busy, request.files, stop));
                }
                // One thread writes the cache. The checking threads hand it what they encoded, so
                // they never wait for each other on the store, and what the store keeps grows in
                // one place rather than among the freed memory of every checking thread.
                let (sink, received) = mpsc::sync_channel::<(Fingerprint, Vec<u8>)>(WRITE_QUEUE);
                if let Some(cache) = request.cache {
                    scope.spawn(move || {
                        for (key, encoded) in received {
                            cache.offer(key, &encoded);
                        }
                    });
                }
                let handles: Vec<_> = (0..threads)
                    .map(|thread| {
                        let slot = busy.get(thread).map(|b| &b.0);
                        let sink = request.cache.is_some().then(|| sink.clone());
                        let schedule = &schedule;
                        let run = &run;
                        scope.spawn(move || {
                            let mut done = Vec::new();
                            let mut counts = Counts::default();
                            loop {
                                let Some(claim) = schedule.next() else {
                                    counts.flush(progress);
                                    return Ok(done);
                                };
                                let i = claim.index;
                                let entry = &request.files[i];
                                if let Some(slot) = slot {
                                    slot.store(i + 1, Ordering::Relaxed);
                                }
                                let outcome = self.check_one(request, run, entry, sink.as_ref())?;
                                drop(claim);
                                if progress.is_some() {
                                    counts.add(
                                        outcome.as_ref().is_some_and(|o| o.cached),
                                        entry.stat.size,
                                        progress,
                                    );
                                }
                                if let Some(outcome) = outcome {
                                    done.push((i, outcome));
                                }
                            }
                        })
                    })
                    .collect();
                drop(sink);
                handles.into_iter().map(|h| h.join().expect("checking threads do not panic")).collect()
            })
        };
        let mut outcomes = Vec::new();
        for part in parts {
            outcomes.extend(part?);
        }
        outcomes.sort_by_key(|(i, _)| *i);
        let mut report = self.report(request, outcomes, progress);
        report.notes =
            environments.iter().filter_map(OnceLock::get).flatten().flat_map(|e| e.notes()).collect();
        Ok(report)
    }

    /// The report of the outcomes of a check, in the order of the files, after the second
    /// phase.
    fn report(
        &self,
        request: &Request<'_>,
        mut outcomes: Vec<(usize, FileOutcome)>,
        progress: Option<&Progress>,
    ) -> Report {
        let mut report = Report::default();
        let mut second: Vec<project::File<'_>> = outcomes
            .iter_mut()
            .filter_map(|(_, o)| {
                let input = o.project.as_ref()?;
                Some(project::File { path: &o.path, input, analysis: o.analysis.as_mut()? })
            })
            .collect();
        report.second_phase = project::run(self, request, &mut second, progress);
        drop(second);
        if let Some(progress) = progress {
            progress.set_phase(Phase::Report);
        }
        for (_, outcome) in outcomes {
            if outcome.unreadable {
                report.unreadable.push(outcome.path);
                continue;
            }
            let Some(mut analysis) = outcome.analysis else { continue };
            // Kept here rather than on the checking threads: copies made there would lie
            // among the freed memory of their parses, which then could not go back to the
            // system while a server waits.
            if let (Some(memory), Some((key, weight))) = (&self.memory, outcome.remember) {
                memory.insert(key, analysis.clone(), weight);
            }
            report.checked += 1;
            report.cached += usize::from(outcome.cached);
            report.contents.insert(outcome.path.clone(), outcome.content);
            if analysis.syntax_errors > 0 {
                report.with_syntax_errors.push(outcome.path.clone());
            }
            if !analysis.positions.is_empty() {
                report.positions.insert(outcome.path.clone(), std::mem::take(&mut analysis.positions));
            }
            let file = finish(analysis, &outcome.path, request.today);
            report.suppressed += file.suppressed;
            report.findings.extend(file.findings);
            report.problems.extend(file.problems);
        }
        tx0_diagnostics::sort_findings(&mut report.findings);
        tx0_diagnostics::sort_findings(&mut report.problems);
        report
    }

    /// Checks `text` as the content of the file `path` of the request's tree, with its
    /// configuration, cache and date, as [`Checker::check`] would if the file held it. Gives
    /// `None` when no rule runs on the path. This is how unsaved buffers and older versions
    /// of a file are checked.
    #[must_use]
    pub fn check_text(&self, request: &Request<'_>, path: &str, text: &str) -> Option<FileReport> {
        let size = u64::try_from(text.len()).unwrap_or(u64::MAX);
        let language = self.pack_at(path, &self.shares(request.files), request.config);
        let plan =
            self.plan(path, size, language, |slot| Arc::new(self.select(request.config, slot, path)))?;
        let pack = plan.pack;
        let facts = project_facts(request.root, path, &plan.pack_rules());
        let environment = plan.language.and_then(|at| self.environment(at, request.root));
        let view = environment.filter(|e| e.covers(path)).and_then(|e| e.view(path, text));
        let content = content_fingerprint(text.as_bytes());
        let key = cache_key(request, pack, path, content, view.as_ref(), plan.key(self), &facts);
        let (analysis, remember) = self.cached(request, key).unwrap_or_else(|| {
            let rules = plan.rules(self);
            let dispatch = plan.dispatch(&rules);
            let analysis = analyze_guarded(pack, &rules, &dispatch, path, text, &facts, view.as_ref());
            let weight = self.store(request, key, &analysis, None);
            (analysis, weight)
        });
        if let (Some(memory), Some(weight)) = (&self.memory, remember) {
            memory.insert(key, analysis.clone(), weight);
        }
        Some(finish(analysis, path, request.today))
    }

    /// The rules of the pack or overlay in slot `at` that run on `path`. Only the rules of a
    /// file's own pack and overlays can run on it, so the configuration is decided for those
    /// alone.
    fn select(&self, config: &Config, at: usize, path: &str) -> Selection {
        let (own, slot) = (self.rules_at(at), self.slot(at));
        let index = &slot.index;
        let rules: Vec<(usize, Effective)> = resolve(&slot.catalog, config, path)
            .into_iter()
            .filter_map(|e| index.get(&e.rule).map(|&i| (i, e)))
            .collect();
        let listed: Vec<_> = rules.iter().map(|(i, e)| (own[*i].as_ref(), e)).collect();
        let key = rules_key(&listed);
        let dispatch = Arc::new(Dispatch::new(&listed));
        Selection { rules, key, dispatch, with_overlays: Mutex::default() }
    }

    /// [`Checker::select`], made once per check for the paths that share a key.
    fn selection(&self, selections: &Selections, config: &Config, at: usize, path: &str) -> Arc<Selection> {
        let key = resolve_key(config, path);
        if let Some(known) = selections[at].lock().expect("selections lock").get(&key) {
            return Arc::clone(known);
        }
        let selection = Arc::new(self.select(config, at, path));
        Arc::clone(selections[at].lock().expect("selections lock").entry(key).or_insert(selection))
    }

    /// An analysis from memory or from the store, with the weight to keep it in memory under
    /// if it came from the store and a memory is kept.
    fn cached(&self, request: &Request<'_>, key: Fingerprint) -> Option<(Analysis, Option<usize>)> {
        if let Some(analysis) = self.memory.as_ref().and_then(|m| m.get(key)) {
            return Some((analysis, None));
        }
        // Decoded straight from the store's read buffer.
        let (analysis, len) = request
            .cache
            .and_then(|c| {
                c.get_with(key, |bytes| encode::decode(bytes).map(|a| (a, bytes.len()))).ok().flatten()
            })
            .flatten()?;
        Some((analysis, self.memory.is_some().then(|| weight(len))))
    }

    /// Stores an analysis in the cache, through `sink` if given, and gives the weight to keep
    /// it in memory under if a memory is kept.
    fn store(
        &self,
        request: &Request<'_>,
        key: Fingerprint,
        analysis: &Analysis,
        sink: Option<&Sink>,
    ) -> Option<usize> {
        if request.cache.is_none() && self.memory.is_none() {
            return None;
        }
        let encoded = encode::analysis(analysis);
        let weight = self.memory.is_some().then(|| weight(encoded.len()));
        put(request, sink, key, encoded);
        weight
    }

    #[allow(
        clippy::too_many_lines,
        reason = "every step of one file's check, from the cache to the second phase's input"
    )]
    fn check_one(
        &self,
        request: &Request<'_>,
        run: &Run<'_>,
        entry: &Entry,
        sink: Option<&Sink>,
    ) -> io::Result<Option<FileOutcome>> {
        let Run { selections, environments, projects, shares } = *run;
        let language = self.pack_at(&entry.path, shares, request.config);
        let Some(plan) = self.plan(&entry.path, entry.stat.size, language, |slot| {
            self.selection(selections, request.config, slot, &entry.path)
        }) else {
            return Ok(None);
        };
        let pack = plan.pack;
        let pack_rules = plan.pack_rules();
        let facts = projects.facts(request.root, &entry.path, &pack_rules);
        let unreadable = || plan.reports_unreadable().then(|| FileOutcome::unreadable(entry));
        let environment = plan
            .language
            .and_then(|at| self.environment_in(environments, at, request.root))
            .filter(|e| e.covers(&entry.path));
        let mut text = None;
        let mut view = None;
        // An entry the index left for the check to hash (see `tx0_index::Options::hash_later`)
        // is hashed here, from the text that is read for the analysis anyway, so that each
        // file is read once.
        let unhashed = entry.content == tx0_index::metadata_fingerprint(&entry.path, &entry.stat);
        if environment.is_some() || unhashed {
            match read_text(request, entry)? {
                Read::Text(t) => text = Some(t),
                Read::Gone => return Ok(None),
                Read::Unreadable => return Ok(unreadable()),
            }
        }
        if let (Some(environment), Some(text)) = (environment, &text) {
            view = environment.view(&entry.path, text);
        }
        let indexed = match &text {
            Some(text) if unhashed => content_fingerprint(text.as_bytes()),
            _ => entry.content,
        };
        let rules_key = plan.key(self);
        let key = cache_key(request, pack, &entry.path, indexed, view.as_ref(), rules_key, &facts);
        let summarize = plan.summarizes();
        let input = |content: Fingerprint, summary| plan.project_input(content, summary);
        if let Some((analysis, weight)) = self.cached(request, key) {
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: true,
                unreadable: false,
                analysis: Some(analysis),
                content: indexed,
                project: input(indexed, None),
                remember: weight.map(|w| (key, w)),
            }));
        }
        let text = match text {
            Some(text) => text,
            None => match read_text(request, entry)? {
                Read::Text(t) => t,
                Read::Gone => return Ok(None),
                Read::Unreadable => return Ok(unreadable()),
            },
        };
        // The file may have changed since the index was refreshed. The analysis is stored
        // under the content it was made from, never under the fingerprint in the index.
        let content = content_fingerprint(text.as_bytes());
        let key = if content == indexed {
            key
        } else {
            cache_key(request, pack, &entry.path, content, view.as_ref(), rules_key, &facts)
        };
        let rules = plan.rules(self);
        let dispatch = plan.dispatch(&rules);
        // The measures of the file come from the same parse and are cached beside the analysis.
        // A file only overlays check has no language whose measures would count. The summary
        // serves only the rules of the second phase; without one among the file's rules it is
        // not made, and made later from the file if another file needs it.
        let wants_summary = summarize && pack_rules.iter().any(|(r, _)| r.project().is_some());
        let (analysis, measures, summary) = if plan.language.is_some() {
            analyze_guarded_measured(
                pack,
                &rules,
                &dispatch,
                &entry.path,
                &text,
                &facts,
                view.as_ref(),
                request.measures,
                wants_summary,
            )
        } else {
            (analyze_guarded(pack, &rules, &dispatch, &entry.path, &text, &facts, None), None, None)
        };
        let weight = self.store(request, key, &analysis, sink);
        if let (Some(_), Some(measures)) = (request.cache, measures) {
            for (key, bytes) in tx0_metrics::cache::entries(request.build, pack.language, &content, &measures)
            {
                put(request, sink, key, bytes);
            }
        }
        let summary = summary.map(|s| {
            let s = std::sync::Arc::new(s);
            let summary_key = project::summary_key(request, pack, &entry.path, content);
            self.project.put_summary(summary_key, &s);
            if request.cache.is_some() {
                put(request, sink, summary_key, s.encode());
            }
            s
        });
        Ok(Some(FileOutcome {
            path: entry.path.clone(),
            cached: false,
            unreadable: false,
            analysis: Some(analysis),
            content,
            project: input(content, summary),
            remember: weight.map(|w| (key, w)),
        }))
    }
}

impl Checker {
    /// For each pack, the number of files among `files` that it alone handles.
    fn shares(&self, files: &[Entry]) -> Vec<usize> {
        let mut shares = vec![0; self.packs.len()];
        let mut handling = Vec::new();
        for entry in files {
            handling.clear();
            handling.extend(
                self.packs.iter().enumerate().filter(|(_, p)| p.handles(&entry.path)).map(|(i, _)| i),
            );
            if let [only] = handling[..] {
                shares[only] += 1;
            }
        }
        shares
    }

    /// The pack that checks `path`. Where several handle it, as the C and the C++ packs
    /// both handle `.h` headers, the one with the most files of its own in the tree, as
    /// `shares` counts them, takes it; on a tie, the first.
    #[cfg(test)]
    fn pack_shared(&self, path: &str, shares: &[usize]) -> Option<&LanguagePack> {
        self.shared_pack(path, shares).map(|at| &self.packs[at])
    }

    /// The position of the pack that checks `path`: of those that handle it, the one with
    /// the most files of its own in the tree, as `shares` counts them; on a tie, the first.
    fn shared_pack(&self, path: &str, shares: &[usize]) -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        for (index, pack) in self.packs.iter().enumerate() {
            if !pack.handles(path) {
                continue;
            }
            let share = shares.get(index).copied().unwrap_or(0);
            if best.is_none_or(|(most, _)| share > most) {
                best = Some((share, index));
            }
        }
        best.map(|(_, index)| index)
    }
}

/// Stores an object in the cache: through `sink`, the one thread that writes the cache during
/// a check, if given, so that the checking threads never wait on the store's lock.
fn put(request: &Request<'_>, sink: Option<&Sink>, key: Fingerprint, bytes: Vec<u8>) {
    match (sink, request.cache) {
        // The writing thread only ends after the checking threads.
        (Some(sink), _) => drop(sink.send((key, bytes))),
        (None, Some(cache)) => cache.offer(key, &bytes),
        (None, None) => {}
    }
}

/// A file's text as the check reads it.
enum Read {
    Text(String),
    /// Removed since the index was refreshed: not part of this check.
    Gone,
    /// Not valid UTF-8.
    Unreadable,
}

fn read_text(request: &Request<'_>, entry: &Entry) -> io::Result<Read> {
    let bytes = match fs::read(request.root.join(&entry.path)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Read::Gone),
        Err(error) => return Err(error),
    };
    Ok(String::from_utf8(bytes).map_or(Read::Unreadable, Read::Text))
}

impl FileOutcome {
    fn unreadable(entry: &Entry) -> Self {
        Self {
            path: entry.path.clone(),
            cached: false,
            unreadable: true,
            analysis: None,
            content: entry.content,
            project: None,
            remember: None,
        }
    }
}

/// [`analyze_planned`], with a panic outside the rules, which it catches itself, as
/// in a parser, reported as a finding of the file instead of ending the check.
fn analyze_guarded(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    plan: &Dispatch,
    path: &str,
    text: &str,
    facts: &[Option<String>],
    view: Option<&View>,
) -> Analysis {
    panic::catch_unwind(AssertUnwindSafe(|| analyze_planned(pack, rules, plan, path, text, facts, view)))
        .unwrap_or_else(|payload| Analysis {
            findings: vec![tx0_rule::failure(path, "the analysis", &*payload)],
            lines: vec![0],
            ..Analysis::default()
        })
}

/// [`analyze_guarded`], with the measures of the file and its summary for the second phase
/// from the same parse.
#[allow(clippy::too_many_arguments, reason = "everything one analysis of a file depends on")]
fn analyze_guarded_measured(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    plan: &Dispatch,
    path: &str,
    text: &str,
    facts: &[Option<String>],
    view: Option<&View>,
    with_measures: bool,
    with_summary: bool,
) -> (Analysis, Option<tx0_metrics::FileMeasures>, Option<tx0_project::Summary>) {
    panic::catch_unwind(AssertUnwindSafe(|| {
        let analyzed = tx0_rule::analyze_planned_measured(
            pack,
            rules,
            plan,
            path,
            text,
            facts,
            view,
            with_measures,
            with_summary,
        );
        (analyzed.analysis, analyzed.measures, analyzed.summary)
    }))
    .unwrap_or_else(|payload| {
        let failed = Analysis {
            findings: vec![tx0_rule::failure(path, "the analysis", &*payload)],
            lines: vec![0],
            ..Analysis::default()
        };
        (failed, None, None)
    })
}

/// The fingerprint of a file's content, as the index takes it.
#[must_use]
pub fn content_fingerprint(bytes: &[u8]) -> Fingerprint {
    let mut hasher = StableHasher::new(tx0_index::CONTENT_DOMAIN);
    hasher.write_raw(bytes);
    hasher.finish()
}

/// Everything the analysis of one file depends on.
fn cache_key(
    request: &Request<'_>,
    pack: &LanguagePack,
    path: &str,
    content: Fingerprint,
    view: Option<&View>,
    rules: RulesKey,
    facts: &[Option<String>],
) -> Fingerprint {
    let mut hasher = StableHasher::new(encode::DOMAIN);
    hasher.write(request.build);
    hasher.write(pack.language.name);
    hasher.write(&pack.language.version);
    hasher.write(path);
    hasher.write(&content);
    // Nothing is added without a view, so that the keys of other files stay as they were.
    if let Some(view) = view {
        hasher.write(&(1u8, view.fingerprint));
    }
    hasher.write(&rules.pack);
    hasher.write(&facts.len());
    for fact in facts {
        match fact {
            Some(fact) => hasher.write(&(1u8, fact)),
            None => hasher.write(&0u8),
        }
    }
    // Likewise nothing without overlays.
    if let Some(overlays) = rules.overlays {
        hasher.write(&(2u8, overlays));
    }
    hasher.finish()
}

/// The rules that run and their configuration, as part of a cache key.
fn rules_key(rules: &[(&dyn Rule, &Effective)]) -> Fingerprint {
    let mut hasher = StableHasher::new(encode::DOMAIN);
    hasher.write(&rules.len());
    for (rule, effective) in rules {
        hasher.write(effective.rule.as_str());
        hasher.write(&rule.info().version);
        hasher.write(effective.level.as_str());
        hasher.write(&effective.params.len());
        for (name, value) in &effective.params {
            hasher.write(name);
            match value {
                ParamValue::Integer(n) => hasher.write(&(0u8, *n)),
                ParamValue::Bool(b) => hasher.write(&(1u8, *b)),
                ParamValue::String(s) => hasher.write(&(2u8, s)),
                ParamValue::List(items) => hasher.write(&(3u8, items)),
            }
        }
    }
    hasher.finish()
}

/// The fact of each rule's project file for the file `path` of the tree under `root`, in
/// the order of the rules. It is read from the nearest file of that name in the directory
/// of the file or one above it, up to `root`, and is `None` for rules without a project
/// file and where there is no such file.
#[must_use]
pub fn project_facts(root: &Path, path: &str, rules: &[(&dyn Rule, &Effective)]) -> Vec<Option<String>> {
    ProjectFiles::default().facts(root, path, rules)
}

/// The project files found during one check, by directory, so that each is read once.
#[derive(Default)]
struct ProjectFiles {
    /// The content of the nearest file of a name, by directory relative to the root.
    found: Mutex<HashMap<ProjectKey, Option<Arc<str>>>>,
}

/// A directory relative to the root, and the name of a project file.
type ProjectKey = (String, &'static str);

impl ProjectFiles {
    fn facts(&self, root: &Path, path: &str, rules: &[(&dyn Rule, &Effective)]) -> Vec<Option<String>> {
        let directory = path.rsplit_once('/').map_or("", |(directory, _)| directory);
        rules
            .iter()
            .map(|(rule, _)| {
                let file = rule.project_file()?;
                self.content(root, directory, file.name).map(|content| (file.fact)(&content))
            })
            .collect()
    }

    /// The content of the file `name` in `directory` or the nearest directory above it.
    fn content(&self, root: &Path, directory: &str, name: &'static str) -> Option<Arc<str>> {
        let key = (directory.to_owned(), name);
        if let Some(known) = self.found.lock().expect("project files lock").get(&key) {
            return known.clone();
        }
        let found = match fs::read_to_string(root.join(directory).join(name)) {
            Ok(text) => Some(Arc::from(text)),
            Err(_) if directory.is_empty() => None,
            Err(_) => self.content(root, directory.rsplit_once('/').map_or("", |(parent, _)| parent), name),
        };
        self.found.lock().expect("project files lock").insert(key, found.clone());
        found
    }
}
