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
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use tx0_config::{Catalog, Config, Effective, ParamValue, resolve_where};
use tx0_diagnostics::Finding;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;
use tx0_rule::{Analysis, FileReport, LanguagePack, Rule, analyze_in, finish};
use tx0_store::SegmentStore;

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
    /// For each checked file, the fingerprint of the content its findings were made from.
    /// The file may have changed since; spans apply only to a text with this fingerprint.
    pub contents: BTreeMap<String, Fingerprint>,
}

struct FileOutcome {
    path: String,
    cached: bool,
    unreadable: bool,
    analysis: Option<Analysis>,
    /// The fingerprint of the content that was analysed.
    content: Fingerprint,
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
        Self { packs, rule_index, catalog, memory: Mutex::new(HashMap::new()) }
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
        let parts: Vec<io::Result<Vec<(usize, FileOutcome)>>> = thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut done = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(entry) = request.files.get(i) else { return Ok(done) };
                            if let Some(outcome) = self.check_one(request, entry, &projects)? {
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
        Ok(report)
    }

    /// Checks `text` as the content of the file `path` of the request's tree, with its
    /// configuration, cache and date, as [`Checker::check`] would if the file held it. Gives
    /// `None` when no rule runs on the path. This is how unsaved buffers and older versions
    /// of a file are checked.
    #[must_use]
    pub fn check_text(&self, request: &Request<'_>, path: &str, text: &str) -> Option<FileReport> {
        let at = self.packs.iter().position(|p| p.handles(path))?;
        let (pack, index) = (&self.packs[at], &self.rule_index[at]);
        let effective = resolve_where(&self.catalog, request.config, path, |r| index.contains_key(&r.id));
        let rules = rules_of(pack, index, &effective);
        if rules.is_empty() {
            return None;
        }
        let facts = project_facts(request.root, path, &rules);
        let key = cache_key(request, pack, path, content_fingerprint(text.as_bytes()), &rules, &facts);
        let analysis = self.cached(request, key).unwrap_or_else(|| {
            let analysis = analyze_guarded(pack, &rules, path, text, &facts);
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
        entry: &Entry,
        projects: &ProjectFiles,
    ) -> io::Result<Option<FileOutcome>> {
        let Some(at) = self.packs.iter().position(|p| p.handles(&entry.path)) else { return Ok(None) };
        let (pack, index) = (&self.packs[at], &self.rule_index[at]);
        let effective =
            resolve_where(&self.catalog, request.config, &entry.path, |r| index.contains_key(&r.id));
        let rules = rules_of(pack, index, &effective);
        if rules.is_empty() {
            return Ok(None);
        }
        let facts = projects.facts(request.root, &entry.path, &rules);
        let key = cache_key(request, pack, &entry.path, entry.content, &rules, &facts);
        if let Some(analysis) = self.cached(request, key) {
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: true,
                unreadable: false,
                analysis: Some(analysis),
                content: entry.content,
            }));
        }
        let bytes = match fs::read(request.root.join(&entry.path)) {
            Ok(bytes) => bytes,
            // Removed since the index was refreshed: not part of this check.
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        // The file may have changed since the index was refreshed. The analysis is stored
        // under the content it was made from, never under the fingerprint in the index.
        let content = content_fingerprint(&bytes);
        let Ok(text) = String::from_utf8(bytes) else {
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: false,
                unreadable: true,
                analysis: None,
                content,
            }));
        };
        let key = if content == entry.content {
            key
        } else {
            cache_key(request, pack, &entry.path, content, &rules, &facts)
        };
        let analysis = analyze_guarded(pack, &rules, &entry.path, &text, &facts);
        self.store(request, key, &analysis);
        Ok(Some(FileOutcome {
            path: entry.path.clone(),
            cached: false,
            unreadable: false,
            analysis: Some(analysis),
            content,
        }))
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

/// [`analyze_in`], with a panic outside the rules, which [`analyze_in`] catches itself, as
/// in a parser, reported as a finding of the file instead of ending the check.
fn analyze_guarded(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
    facts: &[Option<String>],
) -> Analysis {
    panic::catch_unwind(AssertUnwindSafe(|| analyze_in(pack, rules, path, text, facts))).unwrap_or_else(
        |payload| Analysis {
            findings: vec![tx0_rule::failure(path, "the analysis", &*payload)],
            lines: vec![0],
            ..Analysis::default()
        },
    )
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
    rules: &[(&dyn Rule, &Effective)],
    facts: &[Option<String>],
) -> Fingerprint {
    let mut hasher = StableHasher::new(encode::DOMAIN);
    hasher.write(request.tool_version);
    hasher.write(pack.language.name);
    hasher.write(&pack.language.version);
    hasher.write(path);
    hasher.write(&content);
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
    hasher.write(&facts.len());
    for fact in facts {
        match fact {
            Some(fact) => hasher.write(&(1u8, fact)),
            None => hasher.write(&0u8),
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

/// The rules of `pack` that the configuration enables for a file; `index` finds them by id.
fn rules_of<'p, 'e>(
    pack: &'p LanguagePack,
    index: &HashMap<String, usize>,
    effective: &'e [Effective],
) -> Vec<(&'p dyn Rule, &'e Effective)> {
    effective.iter().filter_map(|e| index.get(&e.rule).map(|&i| (pack.rules[i].as_ref(), e))).collect()
}
