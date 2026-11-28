//! `tx0 check`, and the checking that the other commands and the servers share with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;

use tx0_check::{Checker, Report, Request};
use tx0_config::{Config, ParamValue, Reason, Tier, resolve_rule};
use tx0_diagnostics::suppress::Baseline;
use tx0_diagnostics::{Finding, IdError, finding_ids};
use tx0_json::Value;
use tx0_rule::FileReport;
use tx0_store::{Config as StoreConfig, SegmentStore};

use crate::changes::Base;
use crate::report::{self, Options};
use crate::{Context, Error, Target, refreshed, timed, within};

pub(crate) const CONFIG_FILE: &str = "tx0.toml";

/// The baseline file when `tx0.toml` names none.
pub(crate) const BASELINE_FILE: &str = "tx0-baseline.txt";

/// The packs and rules that ship with tx0.
pub(crate) fn checker() -> Checker {
    let mut packs = vec![
        tx0_go_rules::pack(),
        tx0_python_rules::pack(),
        tx0_java_rules::pack(),
        tx0_c_rules::pack(),
        tx0_php_rules::pack(),
    ];
    packs.extend(tx0_ts_rules::packs());
    Checker::new(packs).with_environment("c", tx0_c_rules::environment)
}

/// A tree with its configuration and, when no other process holds it, the cache.
pub(crate) struct Tree<'a> {
    pub(crate) root: PathBuf,
    pub(crate) config: Config,
    pub(crate) checker: &'a Checker,
    pub(crate) context: &'a Context,
    cache: Option<SegmentStore>,
}

impl<'a> Tree<'a> {
    /// Reads `tx0.toml` of `root`, with the tier replaced by `tier` if given.
    pub(crate) fn open(
        root: &Path,
        checker: &'a Checker,
        context: &'a Context,
        tier: Option<Tier>,
    ) -> Result<Self, Error> {
        let mut config = load_config(root, checker)?;
        if let Some(tier) = tier {
            config.tier = tier;
            config.tier_at = None;
        }
        // One process at a time may write the cache. If another holds it, check without it.
        let cache = SegmentStore::open(&context.cache.join("store"), StoreConfig::default()).ok();
        Ok(Self { root: root.to_owned(), config, checker, context, cache })
    }

    pub(crate) fn request<'r>(&'r self, files: &'r [tx0_index::Entry]) -> Request<'r> {
        Request {
            root: &self.root,
            files,
            config: &self.config,
            cache: self.cache.as_ref(),
            today: self.context.today,
            threads: thread::available_parallelism().map_or(1, usize::from),
            tool_version: env!("CARGO_PKG_VERSION"),
        }
    }

    /// Refreshes the index and checks the files within `scope` (all for an empty scope).
    pub(crate) fn check(&self, scope: &[String]) -> Result<Checked, Error> {
        let (index, _) = refreshed(&self.root, self.context)?;
        self.check_index(&index, scope)
    }

    /// Checks the files of an index that are within `scope` (all for an empty scope).
    pub(crate) fn check_index(&self, index: &tx0_index::Index, scope: &[String]) -> Result<Checked, Error> {
        let scoped: Vec<tx0_index::Entry>;
        let files = if scope.is_empty() {
            index.entries()
        } else {
            scoped = index.entries().iter().filter(|e| within(scope, &e.path)).cloned().collect();
            &scoped
        };
        let mut report = timed(self.context, "check", || self.checker.check(&self.request(files)))
            .map_err(|e| Error::Io(self.root.clone(), e))?;
        report.findings.extend(crate::quality::duplicate_findings(self, index.entries(), scope)?);
        if self.context.timings && report.second_phase.files > 0 {
            let s = report.second_phase;
            eprintln!(
                "second phase: {} files, {} types, {} KiB; summaries {} extracted, {} cached, {} parsed again; \
                 {} files checked, {} reused",
                s.files,
                s.types,
                s.bytes / 1024,
                s.extracted,
                s.cached,
                s.reparsed,
                s.rechecked,
                s.reused
            );
        }
        timed(self.context, "sync cache", || self.sync());
        let all = timed(self.context, "merge findings", || {
            let mut all = std::mem::take(&mut report.findings);
            all.append(&mut report.problems);
            tx0_diagnostics::sort_findings(&mut all);
            all
        });
        let (texts, changed) = timed(self.context, "read sources", || {
            let paths: BTreeSet<&str> = all.iter().map(|f| f.path.as_str()).collect();
            read_all(&self.root, &paths.into_iter().collect::<Vec<_>>(), &report.contents)
        });
        let ids = timed(self.context, "finding ids", || finding_ids(&all));
        Ok(Checked { report, all, ids, texts, changed, scope: scope.to_vec(), since: None })
    }

    /// Checks `text` as the content of `path`, through the cache.
    pub(crate) fn check_text(&self, path: &str, text: &str) -> Option<FileReport> {
        self.checker.check_text(&self.request(&[]), path, text)
    }

    /// The cache, when this process holds it.
    pub(crate) fn cache(&self) -> Option<&SegmentStore> {
        self.cache.as_ref()
    }

    /// Writes what was added to the cache.
    pub(crate) fn sync(&self) {
        if let Some(cache) = &self.cache {
            let _ = cache.sync();
        }
    }
}

/// Reads the files at `paths` below `root` on all cores; files that cannot be read as text
/// are left out. A text is kept only if it is the one the findings were made from, by its
/// fingerprint in `contents`: a file that has changed since would put their spans in the
/// wrong places, and is listed apart.
fn read_all(
    root: &Path,
    paths: &[&str],
    contents: &BTreeMap<String, tx0_fingerprint::Fingerprint>,
) -> (BTreeMap<String, String>, BTreeSet<String>) {
    let threads = thread::available_parallelism().map_or(1, usize::from).min(paths.len().div_ceil(64)).max(1);
    let chunk = paths.len().div_ceil(threads).max(1);
    thread::scope(|scope| {
        let parts: Vec<_> = paths
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    let mut texts = Vec::new();
                    let mut changed = Vec::new();
                    for path in part {
                        let Ok(bytes) = fs::read(root.join(path)) else { continue };
                        if contents.get(*path) != Some(&tx0_check::content_fingerprint(&bytes)) {
                            changed.push((*path).to_owned());
                        } else if let Ok(text) = String::from_utf8(bytes) {
                            texts.push(((*path).to_owned(), text));
                        }
                    }
                    (texts, changed)
                })
            })
            .collect();
        let mut texts = BTreeMap::new();
        let mut changed = BTreeSet::new();
        for part in parts {
            let (t, c) = part.join().expect("reading threads do not panic");
            texts.extend(t);
            changed.extend(c);
        }
        (texts, changed)
    })
}

/// Everything a check of a tree produced, with the texts of the files that have findings.
pub(crate) struct Checked {
    /// The counts and file lists of the check; its findings and problems are in `all`.
    pub(crate) report: Report,
    /// Findings and problems with suppressions, sorted.
    pub(crate) all: Vec<Finding>,
    /// The id of each finding of `all`.
    pub(crate) ids: Vec<String>,
    pub(crate) texts: BTreeMap<String, String>,
    /// Files with findings that changed after they were checked, whose texts are not kept.
    pub(crate) changed: BTreeSet<String>,
    /// What was checked; empty for the whole tree.
    pub(crate) scope: Vec<String>,
    /// With `--since` or `--changed`, the changed files, which alone were checked, and what
    /// they were at the revision.
    pub(crate) since: Option<Base>,
}

impl Checked {
    pub(crate) fn sources(&self) -> tx0_diagnostics::Sources<'_> {
        self.texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect()
    }

    /// Whether a path was part of this check.
    pub(crate) fn contains_path(&self, path: &str) -> bool {
        within(&self.scope, path) && self.since.as_ref().is_none_or(|base| base.changed().contains(path))
    }

    /// Whether only part of the tree was checked.
    pub(crate) fn is_partial(&self) -> bool {
        !self.scope.is_empty() || self.since.is_some()
    }

    /// The finding with an id given on the command line or in a tool call.
    pub(crate) fn find(&self, id: &str) -> Result<usize, Error> {
        tx0_diagnostics::resolve_id(id, &self.ids).map_err(|e| match e {
            IdError::Ambiguous(input, ids) => {
                let candidates: Vec<String> = ids
                    .iter()
                    .filter_map(|id| self.ids.iter().position(|i| i == id))
                    .map(|i| format!("{} ({} in {})", self.ids[i], self.all[i].rule, self.all[i].path))
                    .collect();
                Error::Invalid(format!("`{input}` matches several findings: {}", candidates.join(", ")))
            }
            e => Error::Invalid(e.to_string()),
        })
    }
}

/// Checks the tree of `target` and reports in the format of `options`.
pub(crate) fn run(
    target: &Target,
    options: &Options,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let rules = checker();
    let tree = Tree::open(&target.root, &rules, context, options.tier)?;
    let checked = report::check(&tree, &target.scope, options)?;
    let outcome = timed(context, "select", || report::select(&tree, &checked, options))?;
    let rendered = timed(context, "render", || report::render(&tree, &checked, &outcome, options.format));
    timed(context, "write", || out.write_all(rendered.as_bytes()))
        .map_err(|e| Error::Io(PathBuf::from("<output>"), e))?;
    if outcome.summary.passed() { Ok(()) } else { Err(Error::Gate(outcome.summary.gate.unwrap_or_default())) }
}

/// Writes the findings of the tree to a baseline file.
pub(crate) fn baseline(
    target: &Target,
    output: Option<&str>,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let rules = checker();
    let tree = Tree::open(&target.root, &rules, context, None)?;
    let checked = tree.check(&target.scope)?;
    let file = output.map_or_else(
        || target.root.join(tree.config.baseline.as_deref().unwrap_or(BASELINE_FILE)),
        PathBuf::from,
    );
    let baseline = Baseline::of(&checked.all);
    fs::write(&file, baseline.encode()).map_err(|e| Error::Io(file.clone(), e))?;
    writeln!(out, "wrote {} findings to {}", baseline.len(), file.display())
        .map_err(|e| Error::Io(PathBuf::from("<output>"), e))
}

pub(crate) fn load_config(root: &Path, checker: &Checker) -> Result<Config, Error> {
    let path = root.join(CONFIG_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(error) => return Err(Error::Io(path, error)),
    };
    let config = Config::parse(&text)
        .map_err(|errors| Error::Config(path.clone(), errors.iter().map(ToString::to_string).collect()))?;
    let problems = config.check(checker.catalog());
    if problems.is_empty() {
        Ok(config)
    } else {
        Err(Error::Config(path, problems.iter().map(ToString::to_string).collect()))
    }
}

/// The installed rules, one per line: as JSON objects for tools, or as aligned columns. With
/// a path, also whether each rule runs on it.
pub(crate) fn rules_listing(root: &Path, path: Option<&str>, json: bool) -> Result<String, Error> {
    let checker = checker();
    let config = load_config(root, &checker)?;
    // A rule runs on a file only if the file is configured for it and its pack handles the file.
    let pack = path.and_then(|p| checker.packs().iter().find(|pack| pack.handles(p)));
    let mut out = String::new();
    for rule in checker.catalog().rules() {
        let runs = path.and_then(|p| resolve_rule(checker.catalog(), &config, p, &rule.id)).map(|e| {
            e.enabled() && pack.is_some_and(|pack| pack.rules.iter().any(|r| r.info().id == rule.id))
        });
        if json {
            let mut members = vec![
                ("id".to_owned(), Value::String(rule.id.clone())),
                ("tier".to_owned(), Value::String(rule.tier.as_str().into())),
                ("level".to_owned(), Value::String(rule.level.as_str().into())),
                ("summary".to_owned(), Value::String(rule.summary.clone())),
            ];
            members.extend(runs.map(|r| ("runs".to_owned(), Value::Bool(r))));
            let _ = writeln!(out, "{}", Value::Object(members).to_json());
        } else {
            let runs = match runs {
                Some(true) => "  runs",
                Some(false) => "  off ",
                None => "",
            };
            let _ = writeln!(
                out,
                "{:<32} {:<12} {:<8}{runs}  {}",
                rule.id,
                rule.tier.as_str(),
                rule.level.as_str(),
                rule.summary
            );
        }
    }
    Ok(out)
}

/// Why a rule runs on a file or not, step by step, naming lines of `tx0.toml`.
pub(crate) fn why(root: &Path, rule: &str, path: &str) -> Result<String, Error> {
    let checker = checker();
    let config = load_config(root, &checker)?;
    let effective = resolve_rule(checker.catalog(), &config, path, rule)
        .ok_or_else(|| Error::Usage(format!("no rule `{rule}` is installed")))?;
    let mut out = format!("{rule} on {path}: {}\n", effective.level.as_str());
    for reason in &effective.because {
        let line = match reason {
            Reason::Tier { rule_tier, configured, at } => {
                let place = at.map_or_else(
                    || "by default".to_owned(),
                    |at| format!("at line {} of {CONFIG_FILE}", at.line),
                );
                format!("the rule is in tier `{rule_tier}`, the project uses `{configured}` ({place})")
            }
            Reason::Preset { name, at } => format!("preset `{name}` includes it (line {})", at.line),
            Reason::Rule { pattern, at } => format!("`{pattern}` in [rules] (line {})", at.line),
            Reason::Override { pattern, at, override_at } => {
                format!("`{pattern}` in the override at line {} (line {})", override_at.line, at.line)
            }
            Reason::Excluded { glob } => format!("the file matches `{glob}` in exclude"),
        };
        let _ = writeln!(out, "  {line}");
    }
    for (name, value) in &effective.params {
        let _ = writeln!(out, "  parameter {name} = {}", param_value(value));
    }
    Ok(out)
}

pub(crate) fn param_value(value: &ParamValue) -> String {
    match value {
        ParamValue::Integer(n) => n.to_string(),
        ParamValue::Bool(b) => b.to_string(),
        ParamValue::String(s) => format!("{s:?}"),
        ParamValue::List(items) => format!("{items:?}"),
    }
}
