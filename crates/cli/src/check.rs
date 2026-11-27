//! `tx0 check`, and the checking that the servers share with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;

use std::fmt::Write as _;
use tx0_check::{Checker, Report, Request};

use tx0_config::{Config, ParamValue, Reason, resolve_rule};
use tx0_diagnostics::Finding;
use tx0_json::Value;
use tx0_store::{Config as StoreConfig, SegmentStore};

use tx0_diagnostics::LineIndex;

use crate::changes::Changes;
use crate::{Context, Error, refreshed, timed};

pub(crate) const CONFIG_FILE: &str = "tx0.toml";

/// The packs and rules that ship with tx0.
pub(crate) fn checker() -> Checker {
    let mut packs =
        vec![tx0_go_rules::pack(), tx0_python_rules::pack(), tx0_java_rules::pack(), tx0_c_rules::pack()];
    packs.extend(tx0_ts_rules::packs());
    Checker::new(packs)
}

/// Everything a check of a tree produced, with the texts of the files that have findings.
pub(crate) struct Checked {
    pub(crate) report: Report,
    /// Findings and problems with suppressions, sorted.
    pub(crate) all: Vec<Finding>,
    pub(crate) texts: BTreeMap<String, String>,
}

impl Checked {
    pub(crate) fn sources(&self) -> tx0_diagnostics::Sources<'_> {
        self.texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect()
    }
}

/// Checks the tree at `root`: refreshes its index, reads `tx0.toml`, and uses the cache when
/// no other process holds it.
pub(crate) fn check_tree(root: &Path, checker: &Checker, context: &Context) -> Result<Checked, Error> {
    let config = load_config(root, checker)?;
    let (index, _) = refreshed(root, context)?;
    // One process at a time may write the cache. If another holds it, check without it.
    let cache = SegmentStore::open(&context.cache.join("store"), StoreConfig::default()).ok();
    let request = Request {
        root,
        files: index.entries(),
        config: &config,
        cache: cache.as_ref(),
        today: context.today,
        threads: thread::available_parallelism().map_or(1, usize::from),
        tool_version: env!("CARGO_PKG_VERSION"),
    };
    let report =
        timed(context, "check", || checker.check(&request)).map_err(|e| Error::Io(root.to_owned(), e))?;
    if let Some(cache) = &cache {
        let _ = cache.sync();
    }
    let mut all = report.findings.clone();
    all.extend(report.problems.iter().cloned());
    tx0_diagnostics::sort_findings(&mut all);
    let paths: BTreeSet<&str> = all.iter().map(|f| f.path.as_str()).collect();
    let texts = paths
        .into_iter()
        .filter_map(|path| Some((path.to_owned(), fs::read_to_string(root.join(path)).ok()?)))
        .collect();
    Ok(Checked { report, all, texts })
}

pub(crate) fn run(
    root: &Path,
    format: &str,
    since: Option<&str>,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    if !["human", "json", "sarif"].contains(&format) {
        return Err(Error::Usage(format!("unknown format `{format}`, expected human, json or sarif")));
    }
    let mut checked = check_tree(root, &checker(), context)?;
    if let Some(revision) = since {
        let changes =
            Changes::since(root, revision).map_err(|e| Error::Usage(format!("--since {revision}: {e}")))?;
        let line_of = |f: &Finding| {
            let text = checked.texts.get(&f.path).map_or("", String::as_str);
            LineIndex::new(text).position(text, f.span.start).line + 1
        };
        let kept: Vec<Finding> =
            checked.all.iter().filter(|f| changes.contains(&f.path, line_of(f))).cloned().collect();
        checked.all = kept;
        checked.texts.retain(|path, _| checked.all.iter().any(|f| &f.path == path));
    }
    let sources = checked.sources();
    let rendered = match format {
        "json" => tx0_diagnostics::json_lines(&checked.all, &sources),
        "sarif" => tx0_diagnostics::sarif(&checked.all, &sources, env!("CARGO_PKG_VERSION")) + "\n",
        _ => tx0_diagnostics::human(&checked.all, &sources),
    };
    let output = |e| Error::Io(PathBuf::from("<output>"), e);
    out.write_all(rendered.as_bytes()).map_err(output)?;

    let report = &checked.report;
    if format == "human" {
        writeln!(
            out,
            "{} findings in {} files; {} files checked, {} from the cache, {} findings suppressed",
            checked.all.len(),
            checked.texts.len(),
            report.checked,
            report.cached,
            report.suppressed
        )
        .map_err(output)?;
        for path in &report.with_syntax_errors {
            writeln!(out, "note: {path} has syntax errors; its findings may be incomplete")
                .map_err(output)?;
        }
        for path in &report.unreadable {
            writeln!(out, "note: {path} is not valid UTF-8 and was not checked").map_err(output)?;
        }
    }
    if checked.all.is_empty() { Ok(()) } else { Err(Error::Findings(checked.all.len())) }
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
pub(crate) fn explain(root: &Path, rule: &str, path: &str) -> Result<String, Error> {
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
        let value = match value {
            ParamValue::Integer(n) => n.to_string(),
            ParamValue::Bool(b) => b.to_string(),
            ParamValue::String(s) => format!("{s:?}"),
            ParamValue::List(items) => format!("{items:?}"),
        };
        let _ = writeln!(out, "  parameter {name} = {value}");
    }
    Ok(out)
}

/// Applies fixes until no more apply, at most a few rounds, and reports what changed. A fix
/// that overlaps one already chosen in the same file waits for the next round, when it is
/// computed again against the changed text.
pub(crate) fn fix(
    root: &Path,
    unsafe_too: bool,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    use tx0_diagnostics::{Applicability, Edit, apply_edits};
    let output = |e| Error::Io(PathBuf::from("<output>"), e);
    let packs = checker();
    let mut fixed: BTreeMap<String, usize> = BTreeMap::new();
    for _ in 0..4 {
        let checked = check_tree(root, &packs, context)?;
        let mut by_file: BTreeMap<&str, Vec<Vec<Edit>>> = BTreeMap::new();
        for finding in &checked.all {
            let Some(fix) = &finding.fix else { continue };
            let allowed = match fix.applicability {
                Applicability::Safe => true,
                Applicability::Unsafe => unsafe_too,
                Applicability::Suggestion => false,
            };
            if allowed {
                by_file.entry(&finding.path).or_default().push(fix.edits.clone());
            }
        }
        if by_file.is_empty() {
            break;
        }
        for (path, fixes) in by_file {
            let Some(text) = checked.texts.get(path) else { continue };
            let mut chosen: Vec<Edit> = Vec::new();
            let mut count = 0;
            for edits in fixes {
                let mut candidate = chosen.clone();
                candidate.extend(edits);
                if apply_edits(text, &candidate).is_ok() {
                    chosen = candidate;
                    count += 1;
                }
            }
            let Ok(new_text) = apply_edits(text, &chosen) else { continue };
            if count > 0 && new_text != *text {
                fs::write(root.join(path), new_text).map_err(|e| Error::Io(root.join(path), e))?;
                *fixed.entry(path.to_owned()).or_insert(0) += count;
            }
        }
    }
    for (path, count) in &fixed {
        writeln!(out, "fixed {count} in {path}").map_err(output)?;
    }
    writeln!(out, "{} fixes applied in {} files", fixed.values().sum::<usize>(), fixed.len()).map_err(output)
}
