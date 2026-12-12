//! What a check reports: which findings, compared with what, whether they pass the gate,
//! and how they are written.

use std::fmt;
use std::fmt::Write as _;
use std::fs;

use tx0_config::Tier;
use tx0_diagnostics::suppress::Baseline;
use tx0_diagnostics::{
    AgentRefs, Finding, Gone, Look, Paint, RuleMeta, Severity, Status, Summary, paint, symbol,
};
use tx0_index::Index;
use tx0_json::Writer;

use crate::changes;
use crate::check::{BASELINE_FILE, Checked, Tree};
use crate::console::{count, duration, plural};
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
    /// `--tier`, `--profile` and `--use`.
    pub(crate) choice: crate::check::Choice,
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
            choice: crate::check::Choice::default(),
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
        let mut choice = crate::check::Choice::parse(args)?;
        // The security hints of the checks of an agent's own changes, as the hook runs them,
        // only when asked: the format changes how findings are shown, never which.
        if take_flag(args, "--hints") {
            choice = choice.for_agent();
        }
        Ok(Self {
            format,
            since,
            new: take_flag(args, "--new"),
            baseline: take_text(args, "--baseline")?.map(str::to_owned),
            delta: take_flag(args, "--delta"),
            level,
            choice,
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
    let asking = crate::progress::during(format!("asking git what changed since {revision}"));
    let changed = timed(tree.context, "changes", || {
        changes::Pending::start(&tree.root, revision, *since == Since::Head)?.finish()
    })
    .map_err(usage)?;
    // The same files a full refresh would index, decided path by path without a walk.
    let mut index = Index::default();
    let paths: Vec<String> = changed.all().iter().cloned().collect();
    let mut walk = crate::check::index_scope(&tree.root);
    timed(tree.context, "refresh changed", || index.refresh_paths(&mut walk, &paths))
        .map_err(|e| Error::Io(tree.root.clone(), e))?;
    drop(asking);
    let mut checked = tree.check_index(&index, scope, true)?;
    let base = crate::progress::during(format!("checking the changed files as of {revision}"));
    checked.since = Some(timed(tree.context, "base", || changes::base(tree, changed)).map_err(usage)?);
    drop(base);
    // Only the changed files were checked: copies of their findings elsewhere are known from
    // the record.
    let state = State::for_root(&tree.root, tree.context);
    timed(tree.context, "recorded copies", || checked.regard_copies(&state.last));
    Ok(checked)
}

/// Selects the findings to report, records them for the next delta, and evaluates the gate.
pub(crate) fn select(tree: &Tree<'_>, checked: &Checked, options: &Options) -> Result<Outcome, Error> {
    let state = State::for_root(&tree.root, tree.context);
    let previous = if options.delta { crate::last::load(&state.last) } else { None };
    if !tree.context.no_cache {
        crate::timed(tree.context, "save last run", || {
            crate::last::save(&state.last, checked, &tree.source(), None, &tree.runs());
        });
    }
    choose(tree, checked, options, previous)
}

/// [`select`] without recording the findings: what a check without `--delta` reports does not
/// depend on the record, so the record can be written meanwhile. With `--delta`, `previous`
/// is the record as it was before this check.
pub(crate) fn choose(
    tree: &Tree<'_>,
    checked: &Checked,
    options: &Options,
    previous: Option<Vec<crate::last::Entry>>,
) -> Result<Outcome, Error> {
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
            let with_findings: std::collections::HashSet<&str> =
                if checked.report.with_syntax_errors.is_empty() {
                    std::collections::HashSet::new()
                } else {
                    findings.iter().map(|f| f.path.as_str()).collect()
                };
            for path in &checked.report.with_syntax_errors {
                if checked.scope.contains(path) || with_findings.contains(path.as_str()) {
                    writeln!(out, "note: {}", incomplete(path))?;
                }
            }
            for note in skip_notes(checked).into_iter().chain(templated_notes(checked)) {
                writeln!(out, "note: {note}")?;
            }
            Ok(())
        }
        Format::Json => {
            tx0_diagnostics::write_json_lines(out, &findings, &ids, outcome.status.as_deref(), &sources)?;
            for gone in &outcome.gone {
                out.write_str(&gone_json(gone))?;
                out.write_char('\n')?;
            }
            out.write_str(&skipped_lines(&checked.report.skipped))?;
            out.write_str(&templated_lines(&checked.report.templated))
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
            let notes: Vec<String> = checked
                .report
                .skipped
                .iter()
                .map(tx0_check::Skipped::note)
                .chain(checked.report.templated.iter().map(|p| templated(p)))
                .collect();
            tx0_diagnostics::write_sarif_noting(
                out,
                &findings,
                &ids,
                &sources,
                env!("CARGO_PKG_VERSION"),
                &rules,
                &notes,
            )?;
            out.write_char('\n')
        }
        Format::Human => {
            // On standard error, apart from the report: the file is not part of it.
            for note in skip_notes(checked) {
                eprintln!("tx0: {note}");
            }
            human(out, tree, checked, outcome, &findings, &ids, &sources)
        }
    }
}

fn human(
    out: &mut dyn fmt::Write,
    tree: &Tree<'_>,
    checked: &Checked,
    outcome: &Outcome,
    findings: &[&Finding],
    ids: &[&str],
    sources: &dyn tx0_diagnostics::SourceTexts,
) -> fmt::Result {
    tx0_diagnostics::write_human(out, findings, ids, sources)?;
    let (summary, report) = (&outcome.summary, &checked.report);
    let noun = crate::console::noun;
    let (total, files) = (summary.total(), summary.files);
    writeln!(
        out,
        "{total} {} in {files} {}; {} {} checked, {} from the cache, {} {} suppressed",
        noun(total, "finding", "findings"),
        noun(files, "file", "files"),
        report.checked,
        noun(report.checked, "file", "files"),
        report.cached,
        report.suppressed,
        noun(report.suppressed, "finding", "findings")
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
        writeln!(out, "note: {}", incomplete(path))?;
    }
    for path in &report.unreadable {
        writeln!(out, "note: {}", unreadable(path))?;
    }
    for text in templated_notes(checked) {
        writeln!(out, "note: {text}")?;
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

/// The note on a file with syntax errors, in every format.
pub(crate) fn incomplete(path: &str) -> String {
    format!("{path} has syntax errors; its findings may be incomplete")
}

/// The note on a file that was not read as text, in every format.
fn unreadable(path: &str) -> String {
    format!("{path} is not valid UTF-8 and was not checked")
}

/// Findings above which a report on a terminal suggests ways to see fewer.
const MANY: usize = 100;

/// Areas of rules, in the order the summary names them; a rule counts in the first of its
/// tags that is one of them.
const AREAS: [&str; 5] = ["security", "bug", "performance", "maintainability", "style"];

/// The report for a terminal: findings under a header per file, then a summary with the
/// counts by level and area and how long the check took, and hints where they help.
pub(crate) fn terminal(
    out: &mut dyn fmt::Write,
    tree: &Tree<'_>,
    checked: &Checked,
    outcome: &Outcome,
    look: &Look<'_>,
    elapsed: std::time::Duration,
) -> fmt::Result {
    let findings: Vec<&Finding> = outcome.shown.iter().map(|&i| &checked.all[i]).collect();
    let ids: Vec<&str> = outcome.shown.iter().map(|&i| checked.ids[i].as_str()).collect();
    tx0_diagnostics::write_terminal(out, &findings, &ids, &checked.sources(), look)?;
    let (summary, report) = (&outcome.summary, &checked.report);
    counts_line(out, look, summary)?;
    if summary.total() > 0 {
        let mut areas = [0usize; AREAS.len()];
        for &i in &outcome.shown {
            let tags = tree.checker.rule(&checked.all[i].rule).map(|r| r.tags.as_slice());
            if let Some(at) = tags.and_then(|t| AREAS.iter().position(|a| t.iter().any(|tag| tag == a))) {
                areas[at] += 1;
            }
        }
        let named: Vec<String> = AREAS
            .iter()
            .zip(areas)
            .filter(|(_, n)| *n > 0)
            .map(|(a, n)| format!("{a} {}", count(n)))
            .collect();
        if !named.is_empty() {
            out.write_str("  ")?;
            paint(out, look, Paint::Dim, &named.join(" · "))?;
        }
    }
    out.write_char('\n')?;
    let mut line = format!("{} checked in {}", plural(report.checked, "file", "files"), duration(elapsed));
    if report.cached > 0 {
        let _ = write!(line, ", {} from the cache", count(report.cached));
    }
    if report.suppressed > 0 {
        let _ = write!(line, ", {} suppressed", count(report.suppressed));
    }
    paint(out, look, Paint::Dim, &line)?;
    out.write_char('\n')?;
    if summary.omitted > 0 {
        let text =
            format!("{} more findings not shown (--max-findings {})", count(summary.omitted), summary.limit);
        note(out, look, &text)?;
    }
    if let Some(known) = summary.known.filter(|n| *n > 0) {
        note(out, look, &format!("{} more findings are in the baseline", count(known)))?;
    }
    if let (Some(new), Some(fixed)) = (summary.new, summary.fixed) {
        note(out, look, &format!("since the last run: {} new, {} fixed", count(new), count(fixed)))?;
        for gone in &outcome.gone {
            out.write_str("  ")?;
            paint(out, look, Paint::Green, "-")?;
            write!(out, " {}:{}:{}  {}  ", gone.path, gone.line, gone.column, gone.message)?;
            paint(out, look, Paint::Dim, &gone.id)?;
            out.write_char('\n')?;
        }
    }
    for path in &report.with_syntax_errors {
        note(out, look, &incomplete(path))?;
    }
    for path in &report.unreadable {
        note(out, look, &unreadable(path))?;
    }
    for text in skip_notes(checked).into_iter().chain(templated_notes(checked)) {
        note(out, look, &text)?;
    }
    if tree.config.gate.at.is_some() {
        match &summary.gate {
            Some(failed) if !failed.is_empty() => {
                paint(out, look, Paint::BoldRed, "gate failed")?;
                writeln!(out, ": {}", failed.join(", "))?;
            }
            _ => {
                paint(out, look, Paint::BoldGreen, "gate passed")?;
                out.write_char('\n')?;
            }
        }
    }
    // Hints for a first run, on one line each.
    if tree.config.tier == Tier::Default && !tree.root.join(crate::check::CONFIG_FILE).exists() {
        hint(out, look, "no tx0.toml here, so the default rules run; `tx0 init` writes one to change them")?;
    }
    if summary.total() > MANY {
        let fewer = if tree.config.tier == Tier::Default { "`--level error`" } else { "`--tier default`" };
        hint(out, look, &format!("`tx0 ui` browses these findings; {fewer} shows fewer"))?;
    }
    Ok(())
}

/// The counts by level, such as `✖ 2 errors  ▲ 5 warnings  in 4 files`, or that there are
/// none; without a line break.
pub(crate) fn counts_line(out: &mut dyn fmt::Write, look: &Look<'_>, summary: &Summary) -> fmt::Result {
    if summary.total() == 0 {
        return paint(out, look, Paint::BoldGreen, "✔ no findings");
    }
    let mut first = true;
    for (severity, n, one, many) in [
        (Severity::Error, summary.errors, "error", "errors"),
        (Severity::Warning, summary.warnings, "warning", "warnings"),
        (Severity::Note, summary.notes, "note", "notes"),
    ] {
        if n == 0 {
            continue;
        }
        if !first {
            out.write_str("  ")?;
        }
        first = false;
        paint(out, look, Paint::of(severity), &format!("{} {}", symbol(severity), plural(n, one, many)))?;
    }
    write!(out, "  in {}", plural(summary.files, "file", "files"))
}

fn note(out: &mut dyn fmt::Write, look: &Look<'_>, text: &str) -> fmt::Result {
    paint(out, look, Paint::Bold, "note")?;
    writeln!(out, ": {text}")
}

pub(crate) fn hint(out: &mut dyn fmt::Write, look: &Look<'_>, text: &str) -> fmt::Result {
    paint(out, look, Paint::Cyan, "hint")?;
    out.write_str(": ")?;
    paint(out, look, Paint::Dim, text)?;
    out.write_char('\n')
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

/// Writes to `out` and keeps a copy of what was written, up to `limit` bytes: a report is
/// written as it is formatted and kept for reuse, without holding a report too large to be
/// kept.
pub(crate) struct Keeping<'a> {
    pub(crate) out: &'a mut dyn fmt::Write,
    /// What was written, or `None` once it grew past the limit.
    pub(crate) kept: Option<String>,
    pub(crate) limit: usize,
}

impl fmt::Write for Keeping<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.out.write_str(text)?;
        if self.kept.as_ref().is_some_and(|kept| kept.len() + text.len() > self.limit) {
            self.kept = None;
        }
        if let Some(kept) = &mut self.kept {
            kept.push_str(text);
        }
        Ok(())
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
    w.field("type", "fixed");
    w.end_object();
    w.finish()
}

/// Minified files named one by one at most in the notes of the human and agent formats.
const MINIFIED_NAMED: usize = 3;

/// The notes on skipped files for people and agents: one per file, except that many
/// minified files the check was not asked for by name are counted on one line. JSON and
/// SARIF keep one note per file.
pub(crate) fn skip_notes(checked: &Checked) -> Vec<String> {
    let skipped = &checked.report.skipped;
    let named = |s: &&tx0_check::Skipped| checked.scope.contains(&s.path);
    let minified: Vec<&tx0_check::Skipped> =
        skipped.iter().filter(|s| s.reason == tx0_check::Skip::Minified).filter(|s| !named(s)).collect();
    let counted = minified.len() > MINIFIED_NAMED;
    let mut notes: Vec<String> = skipped
        .iter()
        .filter(|s| !counted || s.reason != tx0_check::Skip::Minified || named(s))
        .map(tx0_check::Skipped::note)
        .collect();
    if counted {
        notes.push(format!(
            "{} minified files (long lines with little whitespace) skipped, such as {}",
            minified.len(),
            minified[0].path
        ));
    }
    notes
}

/// Whether a path is a YAML file, whose template note names the kubernetes rules.
fn yaml(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml"))
}

/// The note on a file with template syntax, in every format.
pub(crate) fn templated(path: &str) -> String {
    if !yaml(path) {
        return format!(
            "{path} is a template (Django, Jinja, Go or ERB tags); the rules that read its structure did not check it"
        );
    }
    format!(
        "{path} is a templated YAML file (Helm, Go or Jinja templates); the kubernetes rules and the other rules that read its structure did not check it"
    )
}

/// The notes on files with template syntax for people and agents: one per file for files
/// the check was asked for by name and when there are few, else one line that counts them.
pub(crate) fn templated_notes(checked: &Checked) -> Vec<String> {
    let all = &checked.report.templated;
    let (named, others): (Vec<&String>, Vec<&String>) = all.iter().partition(|p| checked.scope.contains(p));
    let mut notes: Vec<String> = named.iter().map(|p| templated(p)).collect();
    if others.len() > MINIFIED_NAMED && !others.iter().all(|p| yaml(p)) {
        notes.push(format!(
            "{} templates (YAML or XML with Helm, Django, Jinja, Go or ERB tags) were not checked by the rules that read their structure, such as {}",
            others.len(),
            others[0]
        ));
    } else if others.len() > MINIFIED_NAMED {
        notes.push(format!(
            "{} templated YAML files (Helm, Go or Jinja templates) were not checked by the kubernetes rules and the other rules that read their structure, such as {}",
            others.len(),
            others[0]
        ));
    } else {
        notes.extend(others.iter().map(|p| templated(p)));
    }
    notes
}

/// The JSON lines of the notes on files with template syntax, one each.
pub(crate) fn templated_lines(paths: &[String]) -> String {
    let mut out = String::new();
    for path in paths {
        let mut w = Writer::new();
        w.begin_object().field("note", &templated(path)).field("path", path).end_object();
        out.push_str(&w.finish());
        out.push('\n');
    }
    out
}

/// The JSON lines of the notes on skipped files, one each, which end a JSON report.
pub(crate) fn skipped_lines(skipped: &[tx0_check::Skipped]) -> String {
    let mut out = String::new();
    for skipped in skipped {
        let mut w = Writer::new();
        w.begin_object().field("note", &skipped.note());
        // A note about a whole project is about no one file.
        if !skipped.path.is_empty() {
            w.field("path", &skipped.path);
        }
        w.field("type", "note");
        w.end_object();
        out.push_str(&w.finish());
        out.push('\n');
    }
    out
}
