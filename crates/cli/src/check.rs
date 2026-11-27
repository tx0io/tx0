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
use tx0_diagnostics::{Finding, finding_ids};
use tx0_json::Value;
use tx0_rule::FileReport;
use tx0_store::{Cache, Config as StoreConfig};

use crate::report::{self, Options};
use crate::{Context, Error, Target, refreshed, timed, within};

pub(crate) const CONFIG_FILE: &str = "tx0.toml";

/// The baseline file when `tx0.toml` names none.
pub(crate) const BASELINE_FILE: &str = "tx0-baseline.txt";

/// The packs and rules that ship with tx0.
pub(crate) fn checker() -> Checker {
    let mut packs =
        vec![tx0_go_rules::pack(), tx0_python_rules::pack(), tx0_java_rules::pack(), tx0_c_rules::pack()];
    packs.extend(tx0_ts_rules::packs());
    Checker::new(packs)
}

/// The packs and rules that ship with tx0, for a server that checks the same files again
/// and again: analyses are kept in memory up to this many bytes.
pub(crate) fn server_checker() -> Checker {
    let mut packs =
        vec![tx0_go_rules::pack(), tx0_python_rules::pack(), tx0_java_rules::pack(), tx0_c_rules::pack()];
    packs.extend(tx0_ts_rules::packs());
    Checker::with_memory(packs, SERVER_MEMORY)
}

/// What a long-running server keeps of analyses in memory, at most.
const SERVER_MEMORY: usize = 64 << 20;

/// The store of the cache, if it is used: written where possible, read where the directory
/// cannot be written, and absent where it cannot be read or `--no-cache` says so.
pub(crate) fn open_cache(context: &Context) -> Option<Cache> {
    if context.no_cache {
        return None;
    }
    Cache::open(&context.cache.join("store"), store_config(context))
}

fn store_config(context: &Context) -> StoreConfig {
    let default = StoreConfig::default();
    StoreConfig { budget: context.cache_budget.unwrap_or(default.budget), ..default }
}

/// `tx0 cache stats`: where the cache is and how large.
pub(crate) fn cache_stats(context: &Context) -> String {
    let dir = context.cache.join("store");
    let stats = tx0_store::SegmentReader::open(&dir).map(|r| r.stats()).unwrap_or_default();
    format!(
        "{}\n{} objects in {} segments, {} of {}\n",
        context.cache.display(),
        stats.objects,
        stats.segments,
        human_size(stats.bytes),
        human_size(store_config(context).budget),
    )
}

/// `tx0 cache prune`: shrinks the store to the budget, keeping what was read since its
/// segments were written, and removes what crashes left behind.
pub(crate) fn cache_prune(context: &Context, budget: Option<u64>, out: &mut dyn Write) -> Result<(), Error> {
    let dir = context.cache.join("store");
    let io = |e| Error::Io(dir.clone(), e);
    let store = tx0_store::SegmentStore::open(&dir, store_config(context)).map_err(io)?;
    let before = store.stats();
    let budget = budget.unwrap_or(store_config(context).budget);
    store.verify().map_err(io)?;
    let collected = store.collect(budget).map_err(io)?;
    let after = store.stats();
    writeln!(
        out,
        "{} -> {}: removed {} segments and {} objects, kept {} that were used",
        human_size(before.bytes),
        human_size(after.bytes),
        collected.segments,
        collected.dropped,
        collected.kept
    )
    .map_err(|e| Error::Io(PathBuf::from("<output>"), e))
}

fn human_size(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let value = bytes as f64;
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KiB", value / 1024.0),
        1_048_576..1_073_741_824 => format!("{:.1} MiB", value / 1_048_576.0),
        _ => format!("{:.1} GiB", value / 1_073_741_824.0),
    }
}

/// A tree with its configuration and the cache.
pub(crate) struct Tree<'a> {
    pub(crate) root: PathBuf,
    pub(crate) config: Config,
    pub(crate) checker: &'a Checker,
    pub(crate) context: &'a Context,
    cache: Option<Cache>,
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
        let cache = open_cache(context);
        Ok(Self { root: root.to_owned(), config, checker, context, cache })
    }

    fn request<'r>(&'r self, files: &'r [tx0_index::Entry]) -> Request<'r> {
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
        let scoped: Vec<tx0_index::Entry>;
        let files = if scope.is_empty() {
            index.entries()
        } else {
            scoped = index.entries().iter().filter(|e| within(scope, &e.path)).cloned().collect();
            &scoped
        };
        let mut report = timed(self.context, "check", || self.checker.check(&self.request(files)))
            .map_err(|e| Error::Io(self.root.clone(), e))?;
        timed(self.context, "sync cache", || self.sync());
        let all = timed(self.context, "merge findings", || {
            let mut all = std::mem::take(&mut report.findings);
            all.append(&mut report.problems);
            tx0_diagnostics::sort_findings(&mut all);
            all
        });
        let texts = timed(self.context, "read sources", || {
            let paths: BTreeSet<&str> = all.iter().map(|f| f.path.as_str()).collect();
            read_all(&self.root, &paths.into_iter().collect::<Vec<_>>())
        });
        let ids = timed(self.context, "finding ids", || finding_ids(&all));
        Ok(Checked { report, all, ids, texts, scope: scope.to_vec() })
    }

    /// Checks `text` as the content of `path`, through the cache.
    pub(crate) fn check_text(&self, path: &str, text: &str) -> Option<FileReport> {
        self.checker.check_text(&self.request(&[]), path, text)
    }

    /// Writes what was added to the cache.
    pub(crate) fn sync(&self) {
        if let Some(cache) = &self.cache {
            let _ = cache.sync();
        }
    }
}

/// Reads the files at `paths` below `root` on all cores; files that cannot be read as text
/// are left out.
fn read_all(root: &Path, paths: &[&str]) -> BTreeMap<String, String> {
    let threads = thread::available_parallelism().map_or(1, usize::from).min(paths.len().div_ceil(64)).max(1);
    let chunk = paths.len().div_ceil(threads).max(1);
    thread::scope(|scope| {
        let parts: Vec<_> = paths
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .filter_map(|path| {
                            Some(((*path).to_owned(), fs::read_to_string(root.join(path)).ok()?))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts.into_iter().flat_map(|h| h.join().expect("reading threads do not panic")).collect()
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
    /// What was checked; empty for the whole tree.
    pub(crate) scope: Vec<String>,
}

impl Checked {
    pub(crate) fn sources(&self) -> tx0_diagnostics::Sources<'_> {
        self.texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect()
    }

    /// Whether a path was part of this check.
    pub(crate) fn contains_path(&self, path: &str) -> bool {
        within(&self.scope, path)
    }

    /// The finding with an id given on the command line or in a tool call.
    pub(crate) fn find(&self, id: &str) -> Result<usize, Error> {
        tx0_diagnostics::resolve_id(id, &self.ids).map_err(|e| Error::Invalid(e.to_string()))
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
    let checked = tree.check(&target.scope)?;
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
