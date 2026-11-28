//! `tx0 check`, and the checking that the other commands and the servers share with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tx0_check::{Checker, Report, Request};
use tx0_config::{Config, ParamValue, Reason, Tier, resolve_rule};
use tx0_diagnostics::suppress::Baseline;
use tx0_diagnostics::{Finding, IdError, finding_ids};
use tx0_json::Value;
use tx0_rule::FileReport;
use tx0_store::{Config as StoreConfig, SegmentStore};

use crate::changes::Base;
use crate::report::{self, Options};
use crate::reuse;
use crate::{Context, Error, State, Target, refreshed, timed, within};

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
    /// Opened when first needed: a check whose answer is known needs no cache.
    cache: OnceLock<Option<SegmentStore>>,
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
        Ok(Self { root: root.to_owned(), config, checker, context, cache: OnceLock::new() })
    }

    /// The cache, when this process holds it.
    pub(crate) fn cache(&self) -> Option<&SegmentStore> {
        self.cache
            .get_or_init(|| {
                // One process at a time may write the cache. If another holds it, check without it.
                timed(self.context, "open cache", || {
                    SegmentStore::open(&self.context.cache.join("store"), StoreConfig::default()).ok()
                })
            })
            .as_ref()
    }

    pub(crate) fn request<'r>(&'r self, files: &'r [tx0_index::Entry]) -> Request<'r> {
        Request {
            root: &self.root,
            files,
            config: &self.config,
            cache: self.cache(),
            today: self.context.today,
            threads: tx0_index::parallelism().min(files.len()).max(1),
            tool_version: env!("CARGO_PKG_VERSION"),
        }
    }

    /// Refreshes the index and checks the files within `scope` (all for an empty scope).
    pub(crate) fn check(&self, scope: &[String]) -> Result<Checked, Error> {
        let files = self.files(scope)?;
        self.check_files(files.entries(), files.all(), scope)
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
        self.check_files(files, index.entries(), scope)
    }

    /// The files within `scope` (all for an empty scope), from the refreshed index.
    ///
    /// A scope of files, as a hook or an editor gives, looks only at those files: the tree is
    /// not walked and the index is neither read nor written. In a process that answers for a
    /// daemon, the daemon's index is current and nothing is looked at.
    pub(crate) fn files(&self, scope: &[String]) -> Result<Files, Error> {
        if let Some(warm) = crate::daemon::warm(&self.root) {
            // A daemon keeps the index current: nothing needs to be looked at.
            let scoped = (!scope.is_empty()).then(|| {
                let mut sorted = scope.to_vec();
                sorted.sort();
                warm.index.entries().iter().filter(|e| within_sorted(&sorted, &e.path)).cloned().collect()
            });
            return Ok(Files { warm: Some(warm), index: None, scoped });
        }
        if let Some(entries) = timed(self.context, "look at files", || self.files_alone(scope))? {
            return Ok(Files { warm: None, index: None, scoped: Some(entries) });
        }
        let index = refreshed(&self.root, self.context)?.0;
        let scoped = (!scope.is_empty()).then(|| {
            let mut sorted = scope.to_vec();
            sorted.sort();
            index.entries().iter().filter(|e| within_sorted(&sorted, &e.path)).cloned().collect()
        });
        Ok(Files { warm: None, index: Some(index), scoped })
    }

    /// The entries of a scope that names only files, made without the index; `None` for
    /// the whole tree or a scope with directories.
    fn files_alone(&self, scope: &[String]) -> Result<Option<Vec<tx0_index::Entry>>, Error> {
        if scope.is_empty()
            || self.config.duplicates.reported()
            || scope.iter().any(|path| self.root.join(path).is_dir())
        {
            return Ok(None);
        }
        let mut tree = tx0_index::Scope::new(&self.root, tx0_index::Options::default());
        tx0_index::Index::entries_of(&mut tree, scope).map(Some).map_err(|e| Error::Io(self.root.clone(), e))
    }

    /// Checks what is needed to find the findings that `ids` name: through the last-run
    /// record only the files they are in, else the files within `scope` (all for an empty
    /// scope). The ids of the named findings are those the record gives.
    pub(crate) fn check_ids(&self, ids: &[&str], scope: &[String]) -> Result<Checked, Error> {
        if ids.is_empty() {
            return self.check(scope);
        }
        if let Some(checked) = timed(self.context, "find ids", || self.check_recorded(ids, scope))? {
            return Ok(checked);
        }
        self.check(scope)
    }

    /// The check of the files the record says the findings of `ids` are in, if each id names
    /// one recorded finding within `scope` that is still there.
    fn check_recorded(&self, ids: &[&str], scope: &[String]) -> Result<Option<Checked>, Error> {
        if ids.is_empty() {
            return Ok(None);
        }
        let state = State::for_root(&self.root, self.context)?;
        let Some(found) = ids.iter().map(|id| crate::last::find(&state.last, id)).collect::<Option<Vec<_>>>()
        else {
            return Ok(None);
        };
        if !found.iter().all(|f| within(scope, &f.path)) {
            return Ok(None);
        }
        let mut paths: Vec<String> = found.iter().map(|f| f.path.clone()).collect();
        paths.sort();
        paths.dedup();
        let mut checked = self.check(&paths)?;
        let mut positions = Vec::with_capacity(found.len());
        for f in &found {
            let Some(i) = checked
                .all
                .iter()
                .position(|finding| finding.path == f.path && finding.identity.to_hex() == f.identity)
            else {
                return Ok(None);
            };
            checked.ids[i].clone_from(&f.id);
            positions.push(i);
        }
        // Another finding of these files could match an id too; the whole check decides then.
        let unique = ids.iter().zip(&positions).all(|(id, &i)| checked.find(id).is_ok_and(|at| at == i));
        Ok(unique.then_some(checked))
    }

    /// Checks `files`, the files within `scope`; `all` are the files of the tree as far as
    /// they are known, which the search for duplicated code needs.
    pub(crate) fn check_files(
        &self,
        files: &[tx0_index::Entry],
        all: &[tx0_index::Entry],
        scope: &[String],
    ) -> Result<Checked, Error> {
        let mut report = timed(self.context, "check", || self.checker.check(&self.request(files)))
            .map_err(|e| Error::Io(self.root.clone(), e))?;
        report.findings.extend(crate::quality::duplicate_findings(self, all, scope)?);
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

    /// Writes what was added to the cache.
    pub(crate) fn sync(&self) {
        if let Some(Some(cache)) = self.cache.get() {
            let _ = cache.sync();
        }
    }
}

/// Whether `path` is one of the sorted `scope` or below one of them, in time logarithmic in
/// the size of the scope.
fn within_sorted(scope: &[String], path: &str) -> bool {
    let found = |prefix: &str| scope.binary_search_by(|s| s.as_str().cmp(prefix)).is_ok();
    found(path) || path.match_indices('/').any(|(i, _)| found(&path[..i]))
}

/// The files a check looks at.
pub(crate) struct Files {
    warm: Option<std::sync::Arc<crate::daemon::Warm>>,
    index: Option<tx0_index::Index>,
    /// The entries within the scope, when there is one.
    scoped: Option<Vec<tx0_index::Entry>>,
}

impl Files {
    /// Every file of the tree that is known: all with an index or a daemon, else only the
    /// named files.
    pub(crate) fn all(&self) -> &[tx0_index::Entry] {
        match (&self.index, &self.warm) {
            (Some(index), _) => index.entries(),
            (None, Some(warm)) => warm.index.entries(),
            (None, None) => self.entries(),
        }
    }

    pub(crate) fn entries(&self) -> &[tx0_index::Entry] {
        match (&self.scoped, &self.index, &self.warm) {
            (Some(scoped), _, _) => scoped,
            (None, Some(index), _) => index.entries(),
            (None, None, Some(warm)) => warm.index.entries(),
            (None, None, None) => &[],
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

    /// What a partial check covered, as paths and directories: the scope, or with `--since`
    /// the changed files within it.
    pub(crate) fn covered(&self) -> Vec<String> {
        match &self.since {
            Some(base) => base.changed().iter().filter(|p| within(&self.scope, p)).cloned().collect(),
            None => self.scope.clone(),
        }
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
    let state = State::for_root(&tree.root, context)?;
    let reused = options.since.is_none() && !options.delta;
    let files = if reused { Some(tree.files(&target.scope)?) } else { None };
    let key = files.as_ref().and_then(|files| {
        // Duplicated code within the scope depends on every file of the tree.
        let keyed = if tree.config.duplicates.reported() { files.all() } else { files.entries() };
        timed(context, "report key", || reuse::key(&tree, keyed, &target.scope, options))
    });
    if let Some(stored) = key.and_then(|key| timed(context, "load report", || reuse::load(&state, key))) {
        out.write_all(&stored.output).map_err(|e| Error::Io(PathBuf::from("<output>"), e))?;
        return stored.failed.map_or(Ok(()), |failed| Err(Error::Gate(failed)));
    }
    let checked = match &files {
        Some(files) => tree.check_files(files.entries(), files.all(), &target.scope)?,
        None => report::check(&tree, &target.scope, options)?,
    };
    drop(files);
    let outcome = report::select(&tree, &checked, options)?;
    let rendered = report::render(&tree, &checked, &outcome, options.format);
    out.write_all(rendered.as_bytes()).map_err(|e| Error::Io(PathBuf::from("<output>"), e))?;
    // The human format says how many files came from the cache; a report that says fewer
    // than all would not be what the next run says.
    let complete = options.format != report::Format::Human || checked.report.cached == checked.report.checked;
    if let Some(key) = key.filter(|_| complete) {
        let failed = (!outcome.summary.passed()).then(|| outcome.summary.gate.clone().unwrap_or_default());
        timed(context, "save report", || {
            reuse::save(&state, key, &reuse::Stored { output: rendered.into_bytes(), failed });
        });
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
