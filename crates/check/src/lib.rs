//! Checking a tree: which files, which rules, what is cached, and the report.
//!
//! For every file, the configuration decides which rules run. The analysis of a file is
//! stored in the cache under a fingerprint of everything it depends on: the content, the
//! language pack, the tool and the rules with their versions, levels and parameters. A file
//! whose inputs are unchanged is therefore never parsed again, on this machine or, with a
//! shared cache, on any other. Suppressions are applied after the cache, because whether
//! they have expired depends on the date.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::mem;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, mpsc};
use std::thread;

use tx0_config::{Catalog, Config, Effective, ParamValue, path_class, resolve};
use tx0_diagnostics::Finding;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;
use tx0_rule::{Analysis, FileReport, LanguagePack, Rule, analyze, finish};
use tx0_store::Cache;

mod encode;
#[cfg(test)]
mod tests;

/// The installed language packs and the catalog of their rules.
#[derive(Debug)]
pub struct Checker {
    packs: Vec<LanguagePack>,
    catalog: Catalog,
    /// Analyses of this process, by cache key, for long-running servers, which check the
    /// same files again and again; this spares them reading and decoding them from the store
    /// each time. A one-shot run keeps none.
    memory: Option<Memory>,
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
}

struct FileOutcome {
    path: String,
    cached: bool,
    unreadable: bool,
    analysis: Option<Analysis>,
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
        Self { packs, catalog, memory: None }
    }

    /// A checker that keeps analyses in memory, up to about `budget` bytes, for a server
    /// that checks the same files again and again.
    #[must_use]
    pub fn with_memory(packs: Vec<LanguagePack>, budget: usize) -> Self {
        Self { memory: Some(Memory { budget, generations: Mutex::default() }), ..Self::new(packs) }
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
        let next = AtomicUsize::new(0);
        let threads = request.threads.clamp(1, request.files.len().max(1));
        // Largest files first, so that no thread is still busy with a large file when the
        // others have run out of work. The report is ordered by position again below.
        let mut order: Vec<usize> = (0..request.files.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(request.files[i].stat.size));
        let parts: Vec<io::Result<Vec<(usize, FileOutcome)>>> = thread::scope(|scope| {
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
                .map(|_| {
                    let sink = request.cache.is_some().then(|| sink.clone());
                    let (order, next) = (&order, &next);
                    scope.spawn(move || {
                        let mut done = Vec::new();
                        let mut plans = Plans::new();
                        loop {
                            let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) else {
                                return Ok(done);
                            };
                            let entry = &request.files[i];
                            if let Some(outcome) =
                                self.check_one(request, &mut plans, entry, sink.as_ref())?
                            {
                                done.push((i, outcome));
                            }
                        }
                    })
                })
                .collect();
            drop(sink);
            handles.into_iter().map(|h| h.join().expect("checking threads do not panic")).collect()
        });
        let mut outcomes = Vec::new();
        for part in parts {
            outcomes.extend(part?);
        }
        outcomes.sort_by_key(|(i, _)| *i);

        let mut report = Report::default();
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
        Ok(report)
    }

    /// Checks `text` as the content of the file `path` of the request's tree, with its
    /// configuration, cache and date, as [`Checker::check`] would if the file held it. Gives
    /// `None` when no rule runs on the path. This is how unsaved buffers and older versions
    /// of a file are checked.
    #[must_use]
    pub fn check_text(&self, request: &Request<'_>, path: &str, text: &str) -> Option<FileReport> {
        let p = self.packs.iter().position(|p| p.handles(path))?;
        let (pack, plan) = (&self.packs[p], self.plan(request.config, p, path));
        if plan.rules.is_empty() {
            return None;
        }
        let mut content = StableHasher::new(tx0_index::CONTENT_DOMAIN);
        content.write_raw(text.as_bytes());
        let key = file_key(request, pack, path, content.finish(), plan.key);
        let (analysis, remember) = self.cached(request, key).unwrap_or_else(|| {
            let analysis = analyze(pack, &plan.rules_of(pack), path, text);
            let weight = self.store(request, key, &analysis, None);
            (analysis, weight)
        });
        if let (Some(memory), Some(weight)) = (&self.memory, remember) {
            memory.insert(key, analysis.clone(), weight);
        }
        Some(finish(analysis, path, request.today))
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

    /// The rules that run on `path` with pack `p`, with the part of the cache key they make.
    fn plan(&self, config: &Config, p: usize, path: &str) -> Plan {
        let pack = &self.packs[p];
        let effective = resolve(&self.catalog, config, path);
        let key = rules_key(&rules_of(pack, &effective));
        let by_id: BTreeMap<&str, usize> =
            effective.iter().enumerate().map(|(i, e)| (e.rule.as_str(), i)).collect();
        let rules = pack
            .rules
            .iter()
            .enumerate()
            .filter_map(|(r, rule)| Some((r, *by_id.get(rule.info().id.as_str())?)))
            .collect();
        Plan { effective, rules, key }
    }

    fn check_one(
        &self,
        request: &Request<'_>,
        plans: &mut Plans,
        entry: &Entry,
        sink: Option<&Sink>,
    ) -> io::Result<Option<FileOutcome>> {
        let Some(p) = self.packs.iter().position(|p| p.handles(&entry.path)) else { return Ok(None) };
        let pack = &self.packs[p];
        let plan = plans
            .entry((p, path_class(request.config, &entry.path)))
            .or_insert_with(|| self.plan(request.config, p, &entry.path));
        if plan.rules.is_empty() {
            return Ok(None);
        }
        let key = file_key(request, pack, &entry.path, entry.content, plan.key);
        if let Some((analysis, weight)) = self.cached(request, key) {
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: true,
                unreadable: false,
                analysis: Some(analysis),
                remember: weight.map(|w| (key, w)),
            }));
        }
        let bytes = match fs::read(request.root.join(&entry.path)) {
            Ok(bytes) => bytes,
            // Removed since the index was refreshed: not part of this check.
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let Ok(text) = String::from_utf8(bytes) else {
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: false,
                unreadable: true,
                analysis: None,
                remember: None,
            }));
        };
        let analysis = analyze(pack, &plan.rules_of(pack), &entry.path, &text);
        let weight = self.store(request, key, &analysis, sink);
        Ok(Some(FileOutcome {
            path: entry.path.clone(),
            cached: false,
            unreadable: false,
            analysis: Some(analysis),
            remember: weight.map(|w| (key, w)),
        }))
    }
}

/// The rules that run on the paths of one class with one pack. Resolving the configuration
/// visits every installed rule, so it is done once per class and thread, not once per file.
struct Plan {
    effective: Vec<Effective>,
    /// Positions in the pack's rules and in `effective` of the rules that run, in pack order.
    rules: Vec<(usize, usize)>,
    /// What the rules contribute to the cache key.
    key: Fingerprint,
}

/// Plans by pack position and [`path_class`].
type Plans = HashMap<(usize, Vec<bool>), Plan>;

impl Plan {
    fn rules_of<'p>(&'p self, pack: &'p LanguagePack) -> Vec<(&'p dyn Rule, &'p Effective)> {
        self.rules.iter().map(|&(r, e)| (pack.rules[r].as_ref(), &self.effective[e])).collect()
    }
}

/// Everything the analysis of one file depends on.
#[cfg(test)]
fn cache_key(
    request: &Request<'_>,
    pack: &LanguagePack,
    path: &str,
    content: Fingerprint,
    rules: &[(&dyn Rule, &Effective)],
) -> Fingerprint {
    file_key(request, pack, path, content, rules_key(rules))
}

/// The cache key of a file, with the part its rules make from [`rules_key`].
fn file_key(
    request: &Request<'_>,
    pack: &LanguagePack,
    path: &str,
    content: Fingerprint,
    rules: Fingerprint,
) -> Fingerprint {
    let mut hasher = StableHasher::new(encode::DOMAIN);
    hasher.write(request.tool_version);
    hasher.write(pack.language.name);
    hasher.write(&pack.language.version);
    hasher.write(path);
    hasher.write(&content);
    hasher.write(&rules);
    hasher.finish()
}

/// The versions, levels and parameters of the rules that run on a file.
fn rules_key(rules: &[(&dyn Rule, &Effective)]) -> Fingerprint {
    let mut hasher = StableHasher::new("tx0 check rules v1");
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

/// The rules of `pack` that the configuration enables for a file.
fn rules_of<'p, 'e>(
    pack: &'p LanguagePack,
    effective: &'e [Effective],
) -> Vec<(&'p dyn Rule, &'e Effective)> {
    // Looked up by id rather than by scanning the pack for each rule, which costs the square of
    // the number of rules on every file.
    let by_id: BTreeMap<&str, &Effective> = effective.iter().map(|e| (e.rule.as_str(), e)).collect();
    pack.rules.iter().filter_map(|r| by_id.get(r.info().id.as_str()).map(|e| (r.as_ref(), *e))).collect()
}
