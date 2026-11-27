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
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use tx0_config::{Catalog, Config, Effective, ParamValue, resolve};
use tx0_diagnostics::Finding;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;
use tx0_rule::{
    Analysis, Environment, EnvironmentFor, FileReport, LanguagePack, Rule, View, analyze_in, finish,
};
use tx0_store::SegmentStore;

mod encode;
#[cfg(test)]
mod tests;

/// The installed language packs and the catalog of their rules.
#[derive(Debug)]
pub struct Checker {
    packs: Vec<LanguagePack>,
    /// How to make the environment of a tree, by the name of a pack's language.
    environments: Vec<(&'static str, EnvironmentFor)>,
    catalog: Catalog,
    /// Analyses of this process, by cache key. A long-running server checks the same files
    /// again and again; this spares it reading and decoding them from the store each time.
    memory: Mutex<HashMap<Fingerprint, Analysis>>,
}

/// Analyses kept in memory before the memory starts over.
const MEMORY_LIMIT: usize = 200_000;

/// What to check and how.
#[derive(Debug)]
pub struct Request<'a> {
    pub root: &'a Path,
    pub files: &'a [Entry],
    pub config: &'a Config,
    pub cache: Option<&'a SegmentStore>,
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
        Self { packs, environments: Vec::new(), catalog, memory: Mutex::new(HashMap::new()) }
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
        let next = AtomicUsize::new(0);
        let threads = request.threads.clamp(1, request.files.len().max(1));
        let environments = self.environments(request.root);
        let parts: Vec<io::Result<Vec<(usize, FileOutcome)>>> = thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut done = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(entry) = request.files.get(i) else { return Ok(done) };
                            if let Some(outcome) = self.check_one(request, &environments, entry)? {
                                done.push((i, outcome));
                            }
                        }
                    })
                })
                .collect();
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
        let (index, pack) = self.packs.iter().enumerate().find(|(_, p)| p.handles(path))?;
        let effective = resolve(&self.catalog, request.config, path);
        let rules = rules_of(pack, &effective);
        if rules.is_empty() {
            return None;
        }
        let mut content = StableHasher::new(tx0_index::CONTENT_DOMAIN);
        content.write_raw(text.as_bytes());
        let environment = self.environments(request.root).swap_remove(index);
        let view = environment.filter(|e| e.covers(path)).and_then(|e| e.view(path, text));
        let key = cache_key(request, pack, path, content.finish(), view.as_ref(), &rules);
        let analysis = self.cached(request, key).unwrap_or_else(|| {
            let analysis = analyze_in(pack, &rules, path, text, view.as_ref());
            self.store(request, key, &analysis);
            analysis
        });
        Some(finish(analysis, path, request.today))
    }

    /// An analysis from memory or from the store.
    fn cached(&self, request: &Request<'_>, key: Fingerprint) -> Option<Analysis> {
        if let Some(analysis) = self.memory.lock().expect("memory lock").get(&key).cloned() {
            return Some(analysis);
        }
        let analysis = request.cache.and_then(|c| c.get(key).ok().flatten()).and_then(|bytes| {
            let json = String::from_utf8(bytes).ok()?;
            encode::decode(&json)
        })?;
        self.remember(key, &analysis);
        Some(analysis)
    }

    fn store(&self, request: &Request<'_>, key: Fingerprint, analysis: &Analysis) {
        self.remember(key, analysis);
        if let Some(cache) = request.cache {
            // A cache that cannot be written is not a reason to fail the check.
            let _ = cache.insert(key, encode::analysis(analysis).as_bytes());
        }
    }

    fn check_one(
        &self,
        request: &Request<'_>,
        environments: &[Option<Box<dyn Environment>>],
        entry: &Entry,
    ) -> io::Result<Option<FileOutcome>> {
        let Some((index, pack)) = self.packs.iter().enumerate().find(|(_, p)| p.handles(&entry.path)) else {
            return Ok(None);
        };
        let effective = resolve(&self.catalog, request.config, &entry.path);
        let rules = rules_of(pack, &effective);
        if rules.is_empty() {
            return Ok(None);
        }
        let environment = environments[index].as_deref().filter(|e| e.covers(&entry.path));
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
        let key = cache_key(request, pack, &entry.path, entry.content, view.as_ref(), &rules);
        if let Some(analysis) = self.cached(request, key) {
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: true,
                unreadable: false,
                analysis: Some(analysis),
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
        let analysis = analyze_in(pack, &rules, &entry.path, &text, view.as_ref());
        self.store(request, key, &analysis);
        Ok(Some(FileOutcome {
            path: entry.path.clone(),
            cached: false,
            unreadable: false,
            analysis: Some(analysis),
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
        Self { path: entry.path.clone(), cached: false, unreadable: true, analysis: None }
    }
}

impl Checker {
    fn remember(&self, key: Fingerprint, analysis: &Analysis) {
        let mut memory = self.memory.lock().expect("memory lock");
        if memory.len() >= MEMORY_LIMIT {
            // Every entry is keyed by all its inputs, and one that is dropped is read from the
            // store again, so starting over is always correct.
            memory.clear();
        }
        memory.insert(key, analysis.clone());
    }
}

/// Everything the analysis of one file depends on.
fn cache_key(
    request: &Request<'_>,
    pack: &LanguagePack,
    path: &str,
    content: Fingerprint,
    view: Option<&View>,
    rules: &[(&dyn Rule, &Effective)],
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
