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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;

use tx0_config::{Catalog, Config, Effective, ParamValue, excluded, resolve};
use tx0_diagnostics::Finding;
use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;
use tx0_rule::{Analysis, FileReport, LanguagePack, Rule, analyze, finish};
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
    /// For each pack, a catalog of its own rules and every preset. Only the rules of a file's
    /// own pack can run on it, so the configuration is decided for those alone.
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
        Self { packs, rule_index, catalog, pack_catalogs, memory: Mutex::new(HashMap::new()) }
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
        let fixed: Vec<OnceLock<Fixed>> = self.packs.iter().map(|_| OnceLock::new()).collect();
        let parts: Vec<io::Result<Vec<(usize, FileOutcome)>>> = thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut done = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(entry) = request.files.get(i) else { return Ok(done) };
                            if let Some(outcome) = self.check_one(request, entry, &fixed)? {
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
        let at = self.packs.iter().position(|p| p.handles(path))?;
        let (pack, index) = (&self.packs[at], &self.rule_index[at]);
        let effective = resolve(&self.pack_catalogs[at], request.config, path);
        let rules = rules_of(pack, index, &effective);
        if rules.is_empty() {
            return None;
        }
        let mut content = StableHasher::new(tx0_index::CONTENT_DOMAIN);
        content.write_raw(text.as_bytes());
        let key = cache_key(request, pack, path, content.finish(), rules_key(&rules));
        let analysis = self.cached(request, key).unwrap_or_else(|| {
            let analysis = analyze(pack, &rules, path, text);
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
        fixed: &[OnceLock<Fixed>],
    ) -> io::Result<Option<FileOutcome>> {
        let Some(at) = self.packs.iter().position(|p| p.handles(&entry.path)) else { return Ok(None) };
        let (pack, index) = (&self.packs[at], &self.rule_index[at]);
        let resolved;
        let (rules, rules_key) = if request.config.overrides.is_empty() {
            // Without overrides, the configuration is the same for every file of a pack that
            // is not excluded, so it is decided once.
            if excluded(request.config, &entry.path) {
                return Ok(None);
            }
            let fixed = fixed[at].get_or_init(|| {
                Fixed::new(&self.pack_catalogs[at], pack, index, request.config, &entry.path)
            });
            (fixed.rules(pack), fixed.key)
        } else {
            resolved = resolve(&self.pack_catalogs[at], request.config, &entry.path);
            let rules = rules_of(pack, index, &resolved);
            let key = rules_key(&rules);
            (rules, key)
        };
        if rules.is_empty() {
            return Ok(None);
        }
        let key = cache_key(request, pack, &entry.path, entry.content, rules_key);
        if let Some(analysis) = self.cached(request, key) {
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
        self.store(request, key, &analysis);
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

/// The rules that run on every file of a pack, with their configuration, when that does
/// not depend on the path.
struct Fixed {
    effective: Vec<Effective>,
    /// For each rule that runs, its position in the pack and that of its configuration.
    order: Vec<(usize, usize)>,
    key: Fingerprint,
}

impl Fixed {
    fn new(
        catalog: &Catalog,
        pack: &LanguagePack,
        index: &HashMap<String, usize>,
        config: &Config,
        path: &str,
    ) -> Self {
        let effective = resolve(catalog, config, path);
        let order: Vec<(usize, usize)> = effective
            .iter()
            .enumerate()
            .filter_map(|(e, eff)| index.get(&eff.rule).map(|&r| (r, e)))
            .collect();
        let key = rules_key(
            &order.iter().map(|&(r, e)| (pack.rules[r].as_ref(), &effective[e])).collect::<Vec<_>>(),
        );
        Self { effective, order, key }
    }

    fn rules<'p>(&'p self, pack: &'p LanguagePack) -> Vec<(&'p dyn Rule, &'p Effective)> {
        self.order.iter().map(|&(r, e)| (pack.rules[r].as_ref(), &self.effective[e])).collect()
    }
}

/// Everything the analysis of one file depends on.
fn cache_key(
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

/// The rules of `pack` that the configuration enables for a file; `index` finds them by id.
fn rules_of<'p, 'e>(
    pack: &'p LanguagePack,
    index: &HashMap<String, usize>,
    effective: &'e [Effective],
) -> Vec<(&'p dyn Rule, &'e Effective)> {
    effective.iter().filter_map(|e| index.get(&e.rule).map(|&i| (pack.rules[i].as_ref(), e))).collect()
}
