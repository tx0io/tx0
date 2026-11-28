//! What a check reports: which findings, compared with what, whether they pass the gate,
//! and how they are written.

use std::fmt;
use std::fs;

use tx0_config::Tier;
use tx0_diagnostics::suppress::Baseline;
use tx0_diagnostics::{AgentRefs, Finding, Gone, RuleMeta, Severity, Status, Summary};
use tx0_index::{Index, Options as IndexOptions, Scope};
use tx0_json::Writer;

use crate::changes;
use crate::check::{BASELINE_FILE, Checked, Tree};
use crate::{Error, State, take_flag, take_text, take_value, timed};

/// Findings shown by the agent format unless `--max-findings` says otherwise.
pub(crate) const AGENT_LIMIT: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Human,
    Agent,
    Json,
    Sarif,
}

impl Format {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "human" => Some(Self::Human),
            "agent" => Some(Self::Agent),
            "json" => Some(Self::Json),
            "sarif" => Some(Self::Sarif),
            _ => None,
        }
    }
}

/// What findings are compared with to decide which are new.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Since {
    /// The last commit, or nothing when there is none yet.
    Head,
    Revision(String),
}

impl Since {
    /// The revision, and the flag that named it, for messages.
    fn revision(&self) -> (&str, &'static str) {
        match self {
            Self::Head => ("HEAD", "--changed"),
            Self::Revision(revision) => (revision.as_str(), "--since"),
        }
    }
}

/// How a check selects and writes its findings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Options {
    pub(crate) format: Format,
    pub(crate) since: Option<Since>,
    pub(crate) new: bool,
    pub(crate) baseline: Option<String>,
    pub(crate) delta: bool,
    /// The lowest level reported.
    pub(crate) level: Option<Severity>,
    pub(crate) tier: Option<Tier>,
    /// At most this many findings are shown; 0 for all, `None` for the format's default.
    pub(crate) max: Option<usize>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            format: Format::Human,
            since: None,
            new: false,
            baseline: None,
            delta: false,
            level: None,
            tier: None,
            max: None,
        }
    }
}

impl Options {
    /// Takes the options of `tx0 check` out of `args`.
    pub(crate) fn parse(args: &mut Vec<&str>) -> Result<Self, Error> {
        let format = take_text(args, "--format")?.unwrap_or("human");
        let format = Format::parse(format).ok_or_else(|| {
            Error::Usage(format!("unknown format `{format}`, expected human, agent, json or sarif"))
        })?;
        let changed = take_flag(args, "--changed");
        let since = take_text(args, "--since")?;
        let since = match (changed, since) {
            (true, Some(_)) => return Err(Error::Usage("--changed and --since exclude each other".into())),
            (true, None) => Some(Since::Head),
            (false, revision) => revision.map(|r| Since::Revision(r.to_owned())),
        };
        let level = take_text(args, "--level")?.map(level).transpose()?;
        let tier = take_text(args, "--tier")?
            .map(|name| {
                Tier::parse(name).ok_or_else(|| {
                    Error::Usage(format!(
                        "unknown tier `{name}`, expected default, recommended, strict or all"
                    ))
                })
            })
            .transpose()?;
        Ok(Self {
            format,
            since,
            new: take_flag(args, "--new"),
            baseline: take_text(args, "--baseline")?.map(str::to_owned),
            delta: take_flag(args, "--delta"),
            level,
            tier,
            max: take_value(args, "--max-findings")?,
        })
    }

    fn limit(&self) -> usize {
        self.max.unwrap_or(if self.format == Format::Agent { AGENT_LIMIT } else { 0 })
    }
}

pub(crate) fn level(name: &str) -> Result<Severity, Error> {
    match name {
        "error" => Ok(Severity::Error),
        "warning" => Ok(Severity::Warning),
        "note" => Ok(Severity::Note),
        _ => Err(Error::Usage(format!("unknown level `{name}`, expected note, warning or error"))),
    }
}

/// The findings a check reports, as positions in [`Checked::all`], and what is said about
/// them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Outcome {
    /// The findings shown, in output order.
    pub(crate) shown: Vec<usize>,
    /// The status of each shown finding, with `--delta`.
    pub(crate) status: Option<Vec<Status>>,
    pub(crate) gone: Vec<Gone>,
    pub(crate) summary: Summary,
}

/// Checks the tree within `scope`. With `--since` or `--changed`, only the files changed
/// since the revision are looked at: git lists them, and only they are read and checked,
/// so the cost follows the size of the change rather than the size of the tree.
pub(crate) fn check(tree: &Tree<'_>, scope: &[String], options: &Options) -> Result<Checked, Error> {
    let Some(since) = &options.since else { return tree.check(scope) };
    let (revision, flag) = since.revision();
    let usage = |e: String| Error::Usage(format!("{flag} {revision}: {e}"));
    let changed = timed(tree.context, "changes", || {
        changes::Pending::start(&tree.root, revision, *since == Since::Head)?.finish()
    })
    .map_err(usage)?;
    // The same files a full refresh would index, decided path by path without a walk.
    let mut index = Index::default();
    let paths: Vec<String> = changed.all().iter().cloned().collect();
    let mut walk = Scope::new(&tree.root, IndexOptions::default());
    timed(tree.context, "refresh changed", || index.refresh_paths(&mut walk, &paths))
        .map_err(|e| Error::Io(tree.root.clone(), e))?;
    let mut checked = tree.check_index(&index, scope)?;
    checked.since = Some(timed(tree.context, "base", || changes::base(tree, changed)).map_err(usage)?);
    Ok(checked)
}

/// Selects the findings to report, records them for the next delta, and evaluates the gate.
pub(crate) fn select(tree: &Tree<'_>, checked: &Checked, options: &Options) -> Result<Outcome, Error> {
    let state = State::for_root(&tree.root, tree.context)?;
    let previous = if options.delta { crate::last::load(&state.last) } else { None };
    crate::last::save(&state.last, checked);

    let mut kept: Vec<usize> = (0..checked.all.len()).collect();
    if let Some(since) = &options.since {
        let computed;
        let base = if let Some(base) = &checked.since {
            base
        } else {
            let (revision, flag) = since.revision();
            computed = changes::since(tree, revision, *since == Since::Head)
                .map_err(|e| Error::Usage(format!("{flag} {revision}: {e}")))?;
            &computed
        };
        kept.retain(|&i| base.is_new(&checked.all[i]));
    }
    let mut known = None;
    if options.new {
        let baseline = load_baseline(tree, options.baseline.as_deref())?;
        let before = kept.len();
        kept.retain(|&i| !baseline.contains(&checked.all[i]));
        known = Some(before - kept.len());
    }
    if let Some(level) = options.level {
        kept.retain(|&i| checked.all[i].severity <= level);
    }

    let mut summary = Summary::counting(kept.iter().map(|&i| &checked.all[i]));
    summary.known = known;
    summary.gate = Some(tree.config.gate.failures(summary.errors, summary.warnings, summary.notes));

    let mut status = None;
    let mut gone = Vec::new();
    if options.delta {
        let previous = previous.unwrap_or_default();
        let (found, matched) = crate::last::matched(&previous, &checked.all, &checked.scope);
        let marks: Vec<Status> =
            kept.iter().map(|&i| if found[i] { Status::Open } else { Status::New }).collect();
        gone = previous
            .into_iter()
            .zip(matched)
            .filter(|(e, matched)| !matched && checked.contains_path(&e.gone.path))
            .map(|(e, _)| e)
            .filter(|e| options.level.is_none_or(|level| e.severity <= level))
            .map(|e| e.gone)
            .collect();
        summary.new = Some(marks.iter().filter(|s| **s == Status::New).count());
        summary.fixed = Some(gone.len());
        status = Some(marks);
    }

    // The limit keeps the most severe findings, then the order of the report.
    let limit = options.limit();
    let mut shown: Vec<usize> = (0..kept.len()).collect();
    if limit > 0 && shown.len() > limit {
        shown.sort_by_key(|&k| (checked.all[kept[k]].severity, k));
        shown.truncate(limit);
        shown.sort_unstable();
        summary.omitted = kept.len() - limit;
        summary.limit = limit;
    }
    let status = status.map(|marks: Vec<Status>| shown.iter().map(|&k| marks[k]).collect());
    Ok(Outcome { shown: shown.into_iter().map(|k| kept[k]).collect(), status, gone, summary })
}

/// A baseline from `--baseline`, else the file `tx0.toml` names, else the default file.
fn load_baseline(tree: &Tree<'_>, file: Option<&str>) -> Result<Baseline, Error> {
    let path = file.map_or_else(
        || tree.root.join(tree.config.baseline.as_deref().unwrap_or(BASELINE_FILE)),
        std::path::PathBuf::from,
    );
    let text = fs::read_to_string(&path).map_err(|e| {
        Error::Invalid(format!("cannot read the baseline {}: {e}; `tx0 baseline` writes one", path.display()))
    })?;
    Baseline::decode(&text)
        .map_err(|line| Error::Invalid(format!("{}: line {line} is not `rule identity`", path.display())))
}

/// The report in a format.
pub(crate) fn render(tree: &Tree<'_>, checked: &Checked, outcome: &Outcome, format: Format) -> String {
    let mut out = String::new();
    let _ = render_to(&mut out, tree, checked, outcome, format);
    out
}

/// Writes the report in a format to `out` as it is formatted, finding by finding.
pub(crate) fn render_to(
    out: &mut dyn fmt::Write,
    tree: &Tree<'_>,
    checked: &Checked,
    outcome: &Outcome,
    format: Format,
) -> fmt::Result {
    let findings: Vec<&Finding> = outcome.shown.iter().map(|&i| &checked.all[i]).collect();
    let ids: Vec<&str> = outcome.shown.iter().map(|&i| checked.ids[i].as_str()).collect();
    let sources = checked.sources();
    match format {
        Format::Agent => {
            tx0_diagnostics::write_agent(
                out,
                &AgentRefs {
                    summary: &outcome.summary,
                    findings: &findings,
                    ids: &ids,
                    status: outcome.status.as_deref(),
                    gone: &outcome.gone,
                    sources: &sources,
                },
            )?;
            // Syntax errors matter where the agent looks: files it named or that have findings.
            for path in &checked.report.with_syntax_errors {
                if checked.scope.contains(path) || findings.iter().any(|f| &f.path == path) {
                    writeln!(out, "note: {path} has syntax errors; its findings may be incomplete")?;
                }
            }
            Ok(())
        }
        Format::Json => {
            tx0_diagnostics::write_json_lines(out, &findings, &ids, outcome.status.as_deref(), &sources)?;
            for gone in &outcome.gone {
                out.write_str(&gone_json(gone))?;
                out.write_char('\n')?;
            }
            Ok(())
        }
        Format::Sarif => {
            let rules: Vec<RuleMeta<'_>> = tree
                .checker
                .catalog()
                .rules()
                .map(|r| RuleMeta {
                    id: &r.id,
                    summary: &r.summary,
                    level: r.level.as_str(),
                    tier: r.tier.as_str(),
                    tags: &r.tags,
                })
                .collect();
            tx0_diagnostics::write_sarif(out, &findings, &ids, &sources, env!("CARGO_PKG_VERSION"), &rules)?;
            out.write_char('\n')
        }
        Format::Human => human(out, tree, checked, outcome, &findings, &ids, &sources),
    }
}

fn human(
    out: &mut dyn fmt::Write,
    tree: &Tree<'_>,
    checked: &Checked,
    outcome: &Outcome,
    findings: &[&Finding],
    ids: &[&str],
    sources: &tx0_diagnostics::Sources<'_>,
) -> fmt::Result {
    tx0_diagnostics::write_human(out, findings, ids, sources)?;
    let (summary, report) = (&outcome.summary, &checked.report);
    writeln!(
        out,
        "{} findings in {} files; {} files checked, {} from the cache, {} findings suppressed",
        summary.total(),
        summary.files,
        report.checked,
        report.cached,
        report.suppressed
    )?;
    if summary.omitted > 0 {
        writeln!(out, "{} more findings not shown (--max-findings {})", summary.omitted, summary.limit)?;
    }
    if let Some(known) = summary.known.filter(|n| *n > 0) {
        writeln!(out, "{known} more findings are in the baseline")?;
    }
    if let (Some(new), Some(fixed)) = (summary.new, summary.fixed) {
        writeln!(out, "since the last run: {new} new, {fixed} fixed")?;
        for gone in &outcome.gone {
            writeln!(
                out,
                "  fixed: {}:{}:{} {} {}  {}",
                gone.path, gone.line, gone.column, gone.rule, gone.message, gone.id
            )?;
        }
    }
    for path in &report.with_syntax_errors {
        writeln!(out, "note: {path} has syntax errors; its findings may be incomplete")?;
    }
    for path in &report.unreadable {
        writeln!(out, "note: {path} is not valid UTF-8 and was not checked")?;
    }
    // Without a [gate] table the verdict is the number of findings, said above.
    if tree.config.gate.at.is_some() {
        match &summary.gate {
            Some(failed) if !failed.is_empty() => writeln!(out, "gate failed: {}", failed.join(", "))?,
            _ => out.write_str("gate passed\n")?,
        }
    }
    Ok(())
}

/// Text written to a byte stream: the first error of the stream is kept, since formatting
/// can only say that something failed.
pub(crate) struct Stream<'a> {
    pub(crate) inner: &'a mut dyn std::io::Write,
    pub(crate) error: Option<std::io::Error>,
}

impl fmt::Write for Stream<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.inner.write_all(text.as_bytes()).map_err(|error| {
            self.error.get_or_insert(error);
            fmt::Error
        })
    }
}

fn gone_json(gone: &Gone) -> String {
    let mut w = Writer::new();
    w.begin_object()
        .field("id", &gone.id)
        .field("rule", &gone.rule)
        .field("path", &gone.path)
        .field("message", &gone.message)
        .field("status", "fixed");
    w.field_number("line", gone.line.into()).field_number("column", gone.column.into());
    w.end_object();
    w.finish()
}
