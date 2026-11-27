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
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use tx0_config::{Catalog, Config, Effective, ParamValue, resolve};
use tx0_diagnostics::Finding;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;
use tx0_rule::{Analysis, LanguagePack, Rule, analyze, finish};
use tx0_store::SegmentStore;

mod encode;
#[cfg(test)]
mod tests;

/// The installed language packs and the catalog of their rules.
#[derive(Debug)]
pub struct Checker {
    packs: Vec<LanguagePack>,
    catalog: Catalog,
    /// For each pack, the positions of its rules sorted by id, so that the rules of a file
    /// are found without comparing every id with every other.
    by_id: Vec<Vec<usize>>,
    /// For each pack, a catalog of its own rules, which are the only ones that can run on
    /// its files.
    pack_catalogs: Vec<Catalog>,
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
        let by_id = packs
            .iter()
            .map(|pack| {
                let mut order: Vec<usize> = (0..pack.rules.len()).collect();
                order.sort_by(|&a, &b| pack.rules[a].info().id.cmp(&pack.rules[b].info().id));
                order
            })
            .collect();
        let pack_catalogs = packs
            .iter()
            .map(|pack| {
                let mut own = Catalog::new();
                for rule in &pack.rules {
                    own.add_rule(rule.info().clone());
                }
                own
            })
            .collect();
        Self { packs, catalog, by_id, pack_catalogs, memory: Mutex::new(HashMap::new()) }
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
        let parts: Vec<io::Result<Vec<(usize, FileOutcome)>>> = thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut done = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(entry) = request.files.get(i) else { return Ok(done) };
                            if let Some(outcome) = self.check_one(request, entry)? {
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

    fn check_one(&self, request: &Request<'_>, entry: &Entry) -> io::Result<Option<FileOutcome>> {
        let Some(at) = self.packs.iter().position(|p| p.handles(&entry.path)) else { return Ok(None) };
        let (pack, order) = (&self.packs[at], &self.by_id[at]);
        let effective = resolve(&self.pack_catalogs[at], request.config, &entry.path);
        let rules: Vec<(&dyn Rule, &Effective)> = effective
            .iter()
            .filter_map(|e| {
                let found = order
                    .binary_search_by(|&i| pack.rules[i].info().id.as_str().cmp(e.rule.as_str()))
                    .ok()?;
                Some((pack.rules[order[found]].as_ref(), e))
            })
            .collect();
        if rules.is_empty() {
            return Ok(None);
        }
        let key = cache_key(request, pack, entry, &rules);
        if let Some(analysis) = self.memory.lock().expect("memory lock").get(&key).cloned() {
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: true,
                unreadable: false,
                analysis: Some(analysis),
            }));
        }
        if let Some(analysis) = request.cache.and_then(|c| c.get(key).ok().flatten()).and_then(|bytes| {
            let json = String::from_utf8(bytes).ok()?;
            encode::decode(&json)
        }) {
            self.remember(key, &analysis);
            return Ok(Some(FileOutcome {
                path: entry.path.clone(),
                cached: true,
                unreadable: false,
                analysis: Some(analysis),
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
            }));
        };
        let analysis = analyze(pack, &rules, &entry.path, &text);
        self.remember(key, &analysis);
        if let Some(cache) = request.cache {
            // A cache that cannot be written is not a reason to fail the check.
            let _ = cache.insert(key, encode::analysis(&analysis).as_bytes());
        }
        Ok(Some(FileOutcome {
            path: entry.path.clone(),
            cached: false,
            unreadable: false,
            analysis: Some(analysis),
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

/// Everything the analysis of one file depends on.
fn cache_key(
    request: &Request<'_>,
    pack: &LanguagePack,
    entry: &Entry,
    rules: &[(&dyn Rule, &Effective)],
) -> Fingerprint {
    let mut hasher = StableHasher::new(encode::DOMAIN);
    hasher.write(request.tool_version);
    hasher.write(pack.language.name);
    hasher.write(&pack.language.version);
    hasher.write(&entry.path);
    hasher.write(&entry.content);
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
