//! `tx0 check`, and the checking that the other commands and the servers share with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Instant;

use std::sync::Arc;

use tx0_check::{Checker, Progress, Report, Request};
use tx0_config::{Config, ParamValue, Reason, Tier, resolve_rule};
use tx0_diagnostics::suppress::Baseline;
use tx0_diagnostics::{Finding, IdError, finding_ids};
use tx0_json::Value;
use tx0_rule::FileReport;
use tx0_store::{Config as StoreConfig, SegmentStore};

use crate::changes::Base;
use crate::progress::Spinner;
use crate::report::{self, Format, Options};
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

/// A tree with its configuration and, when no other process holds it, the cache.
pub(crate) struct Tree<'a> {
    pub(crate) root: PathBuf,
    pub(crate) config: Config,
    pub(crate) checker: &'a Checker,
    pub(crate) context: &'a Context,
    cache: Option<SegmentStore>,
    /// Where checks count the files they are done with, for a line of progress.
    pub(crate) progress: Option<Arc<Progress>>,
}

impl<'a> Tree<'a> {
    /// Reads `tx0.toml` of `root`, with the tier replaced by `tier` if given.
    pub(crate) fn open(
        root: &Path,
        checker: &'a Checker,
        context: &'a Context,
        tier: Option<Tier>,
    ) -> Result<Self, Error> {
        let mut tree = Self::open_in_memory(root, checker, context, tier)?;
        // One process at a time may write the cache. If another holds it, check without it.
        tree.cache = SegmentStore::open(&context.cache.join("store"), StoreConfig::default()).ok();
        Ok(tree)
    }

    /// Like [`Tree::open`], without the cache on disk: for the configuration alone, and for
    /// servers whose checker already holds the analyses they need in memory.
    pub(crate) fn open_in_memory(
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
        Ok(Self { root: root.to_owned(), config, checker, context, cache: None, progress: None })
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
        let progress = self.progress.as_deref();
        let mut report =
            timed(self.context, "check", || self.checker.check_with(&self.request(files), progress))
                .map_err(|e| Error::Io(self.root.clone(), e))?;
        report.findings.extend(crate::quality::duplicate_findings(self, index.entries(), scope)?);
        tx0_diagnostics::sort_findings(&mut report.findings);
        self.sync();
        let mut all = report.findings.clone();
        all.extend(report.problems.iter().cloned());
        tx0_diagnostics::sort_findings(&mut all);
        let paths: BTreeSet<&str> = all.iter().map(|f| f.path.as_str()).collect();
        // A text is kept only if it is the one the findings were made from: a file that has
        // changed since would put their spans in the wrong places.
        let mut texts = BTreeMap::new();
        let mut changed = BTreeSet::new();
        for path in paths {
            let Ok(bytes) = fs::read(self.root.join(path)) else { continue };
            if report.contents.get(path) != Some(&tx0_check::content_fingerprint(&bytes)) {
                changed.insert(path.to_owned());
                continue;
            }
            if let Ok(text) = String::from_utf8(bytes) {
                texts.insert(path.to_owned(), text);
            }
        }
        let ids = finding_ids(&all);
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

/// Everything a check of a tree produced, with the texts of the files that have findings.
pub(crate) struct Checked {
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
    let start = Instant::now();
    let human = options.format == Format::Human;
    let console = &context.console;
    let rules = checker();
    let mut tree = Tree::open(&target.root, &rules, context, options.tier)?;
    let spinner = (human && console.progress()).then(|| Spinner::start(console, "checking"));
    tree.progress = spinner.as_ref().map(Spinner::progress);
    let checked = report::check(&tree, &target.scope, options)?;
    let outcome = report::select(&tree, &checked, options)?;
    drop(spinner);
    let mut stream = report::Stream { inner: out, error: None };
    let written = if human && console.rich() {
        let links = console.links(&tree.root);
        let look = console.look(links.as_deref());
        report::terminal(&mut stream, &tree, &checked, &outcome, &look, start.elapsed())
    } else {
        report::render_to(&mut stream, &tree, &checked, &outcome, options.format)
    };
    if written.is_err() {
        let error = stream.error.unwrap_or_else(|| std::io::Error::other("formatting failed"));
        return Err(Error::Io(PathBuf::from("<output>"), error));
    }
    if outcome.summary.passed() { Ok(()) } else { Err(Error::Gate(outcome.summary.gate.unwrap_or_default())) }
}

/// Writes the findings of the tree to a baseline file.
pub(crate) fn baseline(
    target: &Target,
    output: Option<&str>,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let console = &context.console;
    let rules = checker();
    let mut tree = Tree::open(&target.root, &rules, context, None)?;
    let spinner = console.progress().then(|| Spinner::start(console, "checking"));
    tree.progress = spinner.as_ref().map(Spinner::progress);
    let checked = tree.check(&target.scope)?;
    drop(spinner);
    let file = output.map_or_else(
        || target.root.join(tree.config.baseline.as_deref().unwrap_or(BASELINE_FILE)),
        PathBuf::from,
    );
    let baseline = Baseline::of(&checked.all);
    fs::write(&file, baseline.encode()).map_err(|e| Error::Io(file.clone(), e))?;
    if !console.rich() {
        return writeln!(out, "wrote {} findings to {}", baseline.len(), file.display())
            .map_err(|e| Error::Io(PathBuf::from("<output>"), e));
    }
    let look = console.look(None);
    let mut text = String::new();
    let _ = tx0_diagnostics::paint(&mut text, &look, tx0_diagnostics::Paint::BoldGreen, "✔");
    let shown = file.strip_prefix(&tree.root).unwrap_or(&file).display().to_string();
    let _ =
        writeln!(text, " wrote {} to {shown}", crate::console::plural(baseline.len(), "finding", "findings"));
    let _ = report::hint(&mut text, &look, "`tx0 check --new` reports only the findings that are not in it");
    out.write_all(text.as_bytes()).map_err(|e| Error::Io(PathBuf::from("<output>"), e))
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
    rules_listing_with(&checker(), root, path, json)
}

/// [`rules_listing`] with a checker that is already built.
pub(crate) fn rules_listing_with(
    checker: &Checker,
    root: &Path,
    path: Option<&str>,
    json: bool,
) -> Result<String, Error> {
    let config = load_config(root, checker)?;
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
    why_with(&checker(), root, rule, path)
}

/// [`why`] with a checker that is already built.
pub(crate) fn why_with(checker: &Checker, root: &Path, rule: &str, path: &str) -> Result<String, Error> {
    let config = load_config(root, checker)?;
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
