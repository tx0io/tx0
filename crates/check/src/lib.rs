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

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use tx0_config::{Catalog, Config, Effective, ParamValue, resolve, resolve_key};
use tx0_diagnostics::Finding;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;
use tx0_rule::{
    Analysis, Environment, EnvironmentFor, FileReport, LanguagePack, Rule, View, analyze_with_view, finish,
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
    /// For each pack, its rules by id, as positions in its list.
    rule_index: Vec<HashMap<String, usize>>,
    /// How to make the environment of a tree, by the name of a pack's language.
    environments: Vec<(&'static str, EnvironmentFor)>,
    catalog: Catalog,
    /// For each pack, a catalog of its own rules and every preset. Only the rules of a file's
    /// own pack can run on it, so the configuration is decided for those alone.
    pack_catalogs: Vec<Catalog>,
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
}

impl Selection {
    fn rules<'p>(&'p self, pack: &'p LanguagePack) -> Vec<(&'p dyn Rule, &'p Effective)> {
        self.rules.iter().map(|(i, e)| (pack.rules[*i].as_ref(), e)).collect()
    }
}

/// The selections of one check: for each pack, by the parts of the configuration that apply
/// to a path, as [`resolve_key`] gives them. Most files of a project share these, so each
/// selection is made once per check rather than once per file.
type Selections = Vec<Mutex<HashMap<Vec<bool>, Arc<Selection>>>>;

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
    /// Part of every cache key, so a new version of the tool never reuses old results.
    pub tool_version: &'a str,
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
    /// What the second phase did.
    pub second_phase: SecondPhase,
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
        let mut catalog = Catalog::new();
        for pack in &packs {
            for rule in &pack.rules {
                catalog.add_rule(rule.info().clone());
            }
        }
        let rule_index = packs
            .iter()
            .map(|pack| pack.rules.iter().enumerate().map(|(i, rule)| (rule.info().id.clone(), i)).collect())
            .collect();
        let pack_catalogs = packs
            .iter()
            .map(|pack| {
                let mut own = Catalog::new();
                for rule in &pack.rules {
                    own.add_rule(rule.info().clone());
                }
                for preset in catalog.presets() {
                    own.add_preset(preset.clone());
                }
                own
            })
            .collect();
        Self {
            packs,
            rule_index,
            environments: Vec::new(),
            catalog,
            pack_catalogs,
            memory: None,
            project: project::Memory::default(),
        }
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

    /// The environments of the packs for a tree, in the order of the packs.
    fn environments(&self, root: &Path) -> Vec<Option<Box<dyn Environment>>> {
        self.packs
            .iter()
            .map(|pack| {
                let (_, make) = self.environments.iter().find(|(name, _)| *name == pack.language.name)?;
                make(root)
            })
            .collect()
    }

    #[must_use]
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    #[must_use]
    pub fn packs(&self) -> &[LanguagePack] {
        &self.packs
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
    pub fn check_with(&self, request: &Request<'_>, progress: Option<&Progress>) -> io::Result<Report> {
        if let Some(progress) = progress {
            progress.add_total(request.files.len());
            progress.add_bytes(0, request.files.iter().map(|e| e.stat.size).sum());
            progress.set_phase(Phase::Analysing);
        }
        let next = AtomicUsize::new(0);
        let projects = ProjectFiles::default();
        let threads = request.threads.clamp(1, request.files.len().max(1));
        let selections: Selections = self.packs.iter().map(|_| Mutex::default()).collect();
        // Largest files first, so that no thread is still busy with a large file when the
        // others have run out of work. The report is ordered by position again below.
        let mut order: Vec<usize> = (0..request.files.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(request.files[i].stat.size));
        let environments = self.environments(request.root);
        // Only a check with a display says which file each thread is at.
        let busy: Vec<Busy> =
            if progress.is_some() { (0..threads).map(|_| Busy::default()).collect() } else { Vec::new() };
        let stop = (Mutex::new(false), std::sync::Condvar::new());
        let parts: Vec<io::Result<Vec<(usize, FileOutcome)>>> = thread::scope(|scope| {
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
                        // A cache that cannot be written is not a reason to fail the check.
                        let _ = cache.insert(key, &encoded);
                    }
                });
            }
            let handles: Vec<_> = (0..threads)
                .map(|thread| {
                    let slot = busy.get(thread).map(|b| &b.0);
                    let sink = request.cache.is_some().then(|| sink.clone());
                    let (order, next) = (&order, &next);
                    let (selections, environments, projects) = (&selections, &environments, &projects);
                    scope.spawn(move || {
                        let mut done = Vec::new();
                        let mut counts = Counts::default();
                        loop {
                            let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) else {
                                counts.flush(progress);
                                return Ok(done);
                            };
                            let entry = &request.files[i];
                            if let Some(slot) = slot {
                                slot.store(i + 1, Ordering::Relaxed);
                            }
                            let outcome = self.check_one(
                                request,
                                selections,
                                environments,
                                entry,
                                projects,
                                sink.as_ref(),
                            )?;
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
            let parts =
                handles.into_iter().map(|h| h.join().expect("checking threads do not panic")).collect();
            *stop.0.lock().expect("stop lock") = true;
            stop.1.notify_all();
            parts
        });
        let mut outcomes = Vec::new();
        for part in parts {
            outcomes.extend(part?);
        }
        outcomes.sort_by_key(|(i, _)| *i);
        Ok(self.report(request, outcomes, progress))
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
            let Some(analysis) = outcome.analysis else { continue };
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
        let at = self.packs.iter().position(|p| p.handles(path))?;
        let pack = &self.packs[at];
        let selection = self.select(request.config, at, path);
        let rules = selection.rules(pack);
        if rules.is_empty() {
            return None;
        }
        let facts = project_facts(request.root, path, &rules);
        let environment = self.environments(request.root).swap_remove(at);
        let view = environment.filter(|e| e.covers(path)).and_then(|e| e.view(path, text));
        let content = content_fingerprint(text.as_bytes());
        let key = cache_key(request, pack, path, content, view.as_ref(), selection.key, &facts);
        let (analysis, remember) = self.cached(request, key).unwrap_or_else(|| {
            let analysis = analyze_guarded(pack, &rules, path, text, &facts, view.as_ref());
            let weight = self.store(request, key, &analysis, None);
            (analysis, weight)
        });
        if let (Some(memory), Some(weight)) = (&self.memory, remember) {
            memory.insert(key, analysis.clone(), weight);
        }
        Some(finish(analysis, path, request.today))
    }

    /// The rules of the pack at `at` that run on `path`. Only the rules of a file's own pack
    /// can run on it, so the configuration is decided for those alone.
    fn select(&self, config: &Config, at: usize, path: &str) -> Selection {
        let (pack, index) = (&self.packs[at], &self.rule_index[at]);
        let rules: Vec<(usize, Effective)> = resolve(&self.pack_catalogs[at], config, path)
            .into_iter()
            .filter_map(|e| index.get(&e.rule).map(|&i| (i, e)))
            .collect();
        let key = rules_key(&rules.iter().map(|(i, e)| (pack.rules[*i].as_ref(), e)).collect::<Vec<_>>());
        Selection { rules, key }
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
        match (sink, request.cache) {
            // The writing thread only ends after the checking threads.
            (Some(sink), _) => drop(sink.send((key, encoded))),
            // A cache that cannot be written is not a reason to fail the check.
            (None, Some(cache)) => drop(cache.insert(key, &encoded)),
            (None, None) => {}
        }
        weight
    }

    fn check_one(
        &self,
        request: &Request<'_>,
        selections: &Selections,
        environments: &[Option<Box<dyn Environment>>],
        entry: &Entry,
        projects: &ProjectFiles,
        sink: Option<&Sink>,
    ) -> io::Result<Option<FileOutcome>> {
        let Some(at) = self.packs.iter().position(|p| p.handles(&entry.path)) else { return Ok(None) };
        let pack = &self.packs[at];
        let selection = self.selection(selections, request.config, at, &entry.path);
        let rules = selection.rules(pack);
        if rules.is_empty() {
            return Ok(None);
        }
        let facts = projects.facts(request.root, &entry.path, &rules);
        let environment = environments[at].as_deref().filter(|e| e.covers(&entry.path));
        let mut text = None;
        let mut view = None;
        if let Some(environment) = environment {
            match read_text(request, entry)? {
                Read::Text(t) => {
                    view = environment.view(&entry.path, &t);
                    text = Some(t);
                }
                Read::Gone => return Ok(None),
                Read::Unreadable => return Ok(Some(FileOutcome::unreadable(entry))),
            }
        }
        let key = cache_key(request, pack, &entry.path, entry.content, view.as_ref(), selection.key, &facts);
        let pack_index = self.packs.iter().position(|p| std::ptr::eq(p, pack)).unwrap_or(0);
        let input = |content: Fingerprint, summary| {
            pack.summarize.map(|_| project::Input {
                pack: pack_index,
                content,
                summary,
                rules: rules
                    .iter()
                    .filter(|(r, _)| r.project().is_some())
                    .filter_map(|(r, e)| {
                        let index = pack.rules.iter().position(|x| std::ptr::eq(x.info(), r.info()))?;
                        Some((index, (*e).clone()))
                    })
                    .collect(),
            })
        };
        if let Some((analysis, weight)) = self.cached(request, key) {
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: true,
                unreadable: false,
                analysis: Some(analysis),
                content: entry.content,
                project: input(entry.content, None),
                remember: weight.map(|w| (key, w)),
            }));
        }
        let text = match text {
            Some(text) => text,
            None => match read_text(request, entry)? {
                Read::Text(t) => t,
                Read::Gone => return Ok(None),
                Read::Unreadable => return Ok(Some(FileOutcome::unreadable(entry))),
            },
        };
        // The file may have changed since the index was refreshed. The analysis is stored
        // under the content it was made from, never under the fingerprint in the index.
        let content = content_fingerprint(text.as_bytes());
        let key = if content == entry.content {
            key
        } else {
            cache_key(request, pack, &entry.path, content, view.as_ref(), selection.key, &facts)
        };
        // The measures of the file come from the same parse and are cached beside the analysis.
        // The summary serves only the rules of the second phase; without one among the
        // file's rules it is not made, and made later from the file if another file needs it.
        let wants_summary = pack.summarize.is_some() && rules.iter().any(|(r, _)| r.project().is_some());
        let (analysis, measures, summary) =
            analyze_guarded_measured(pack, &rules, &entry.path, &text, &facts, view.as_ref(), wants_summary);
        let weight = self.store(request, key, &analysis, sink);
        if let (Some(cache), Some(measures)) = (request.cache, measures) {
            for (key, bytes) in tx0_metrics::cache::entries(pack.language, &content, &measures) {
                let _ = cache.insert(key, &bytes);
            }
        }
        let summary = summary.map(|s| {
            let s = std::sync::Arc::new(s);
            let summary_key = project::summary_key(request, pack, &entry.path, content);
            project::remember_summary(self, request, summary_key, &s);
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

/// [`analyze_with_view`], with a panic outside the rules, which it catches itself, as
/// in a parser, reported as a finding of the file instead of ending the check.
fn analyze_guarded(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
    facts: &[Option<String>],
    view: Option<&View>,
) -> Analysis {
    panic::catch_unwind(AssertUnwindSafe(|| analyze_with_view(pack, rules, path, text, facts, view)))
        .unwrap_or_else(|payload| Analysis {
            findings: vec![tx0_rule::failure(path, "the analysis", &*payload)],
            lines: vec![0],
            ..Analysis::default()
        })
}

/// [`analyze_guarded`], with the measures of the file and its summary for the second phase
/// from the same parse.
fn analyze_guarded_measured(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
    facts: &[Option<String>],
    view: Option<&View>,
    with_summary: bool,
) -> (Analysis, Option<tx0_metrics::FileMeasures>, Option<tx0_project::Summary>) {
    panic::catch_unwind(AssertUnwindSafe(|| {
        let analyzed = tx0_rule::analyze_measured(pack, rules, path, text, facts, view, with_summary);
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
    rules: Fingerprint,
    facts: &[Option<String>],
) -> Fingerprint {
    let mut hasher = StableHasher::new(encode::DOMAIN);
    hasher.write(request.tool_version);
    hasher.write(pack.language.name);
    hasher.write(&pack.language.version);
    hasher.write(path);
    hasher.write(&content);
    // Nothing is added without a view, so that the keys of other files stay as they were.
    if let Some(view) = view {
        hasher.write(&(1u8, view.fingerprint));
    }
    hasher.write(&rules);
    hasher.write(&facts.len());
    for fact in facts {
        match fact {
            Some(fact) => hasher.write(&(1u8, fact)),
            None => hasher.write(&0u8),
        }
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
