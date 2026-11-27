//! Checking a tree: which files, which rules, what is cached, and the report.
//!
//! For every file, the configuration decides which rules run. The analysis of a file is
//! stored in the cache under a fingerprint of everything it depends on: the content, the
//! language pack, the tool and the rules with their versions, levels and parameters. A file
//! whose inputs are unchanged is therefore never parsed again, on this machine or, with a
//! shared cache, on any other. Suppressions are applied after the cache, because whether
//! they have expired depends on the date.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::mem;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use tx0_config::{Catalog, Config, Effective, ParamValue, resolve, resolve_key};
use tx0_diagnostics::Finding;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;
use tx0_rule::{Analysis, FileReport, LanguagePack, Rule, analyze_in, finish};
use tx0_store::Cache;

mod encode;
#[cfg(test)]
mod tests;

/// The installed language packs and the catalog of their rules.
#[derive(Debug)]
pub struct Checker {
    packs: Vec<LanguagePack>,
    /// For each pack, its rules by id, as positions in its list.
    rule_index: Vec<HashMap<String, usize>>,
    catalog: Catalog,
    /// For each pack, a catalog of its own rules and every preset. Only the rules of a file's
    /// own pack can run on it, so the configuration is decided for those alone.
    pack_catalogs: Vec<Catalog>,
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

/// An estimate of the memory an analysis takes, from the size of its encoding.
fn weight(encoded_len: usize) -> usize {
    256 + encoded_len * 4
}

/// Encoded analyses on their way to the thread that writes the cache.
type Sink = mpsc::SyncSender<(Fingerprint, Vec<u8>)>;

/// Encoded analyses that may wait for the writing thread before checking threads wait too.
const WRITE_QUEUE: usize = 4096;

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
        Self { packs, rule_index, catalog, pack_catalogs, memory: None }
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
        let projects = ProjectFiles::default();
        let threads = request.threads.clamp(1, request.files.len().max(1));
        let selections: Selections = self.packs.iter().map(|_| Mutex::default()).collect();
        let parts: Vec<io::Result<Vec<(usize, FileOutcome)>>> = thread::scope(|scope| {
            // One thread writes the cache. The checking threads hand it what they encoded, so
            // they never wait for each other on the store.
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
                    let (next, selections, projects) = (&next, &selections, &projects);
                    scope.spawn(move || {
                        let mut done = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(entry) = request.files.get(i) else { return Ok(done) };
                            if let Some(outcome) =
                                self.check_one(request, selections, entry, projects, sink.as_ref())?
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
            // Kept here, on one thread, rather than on the checking threads.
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
        let at = self.packs.iter().position(|p| p.handles(path))?;
        let pack = &self.packs[at];
        let selection = self.select(request.config, at, path);
        let rules = selection.rules(pack);
        if rules.is_empty() {
            return None;
        }
        let mut content = StableHasher::new(tx0_index::CONTENT_DOMAIN);
        content.write_raw(text.as_bytes());
        let facts = project_facts(request.root, path, &rules);
        let key = cache_key(request, pack, path, content.finish(), selection.key, &facts);
        let (analysis, remember) = self.cached(request, key).unwrap_or_else(|| {
            let analysis = analyze_in(pack, &rules, path, text, &facts);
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
        let key = cache_key(request, pack, &entry.path, entry.content, selection.key, &facts);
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
        let analysis = analyze_in(pack, &rules, &entry.path, &text, &facts);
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

/// Everything the analysis of one file depends on.
fn cache_key(
    request: &Request<'_>,
    pack: &LanguagePack,
    path: &str,
    content: Fingerprint,
    rules: Fingerprint,
    facts: &[Option<String>],
) -> Fingerprint {
    let mut hasher = StableHasher::new(encode::DOMAIN);
    hasher.write(request.tool_version);
    hasher.write(pack.language.name);
    hasher.write(&pack.language.version);
    hasher.write(path);
    hasher.write(&content);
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
