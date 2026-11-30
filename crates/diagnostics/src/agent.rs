//! The format for coding agents: what a model needs to act on findings, in few tokens.
//!
//! ```text
//! tx0: 1 finding (1 warning) in 1 file; gate failed: findings 1 > 0
//! main.go
//!   3fa9c2e1 5:2 warning tx0/go:self-assignment `x` is assigned to itself
//!     5 |     x = x
//!       |     ^
//!     note: an assignment of a value to itself has no effect
//! next: tx0 explain ID | tx0 suppress ID --reason TEXT
//! ```
//!
//! The summary comes first, so a reader that stops early still has the verdict. Paths are
//! written once per file. Source lines are given as they are, tabs included, so they can be
//! matched against the file; long lines are cut to a window around the finding. A fix is
//! shown as a unified diff without context.

use std::fmt::{self, Write as _};

use crate::diff::edit_hunks_indexed;
use crate::render::{Current, Located, SourceTexts, locate};
use crate::{Finding, LineIndex, Severity, Span};

/// Source lines longer than this many characters are cut around the finding.
const LINE_WINDOW: usize = 160;

/// Diff lines longer than this are not shown; the diff is offered by command instead.
const DIFF_LINE_LIMIT: usize = 240;

/// Counts and verdicts for the first line of a report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub errors: usize,
    pub warnings: usize,
    pub notes: usize,
    /// Files with findings.
    pub files: usize,
    /// Findings left out by a limit, and the limit.
    pub omitted: usize,
    pub limit: usize,
    /// Compared with the previous run: findings that are new and those that are gone.
    pub new: Option<usize>,
    pub fixed: Option<usize>,
    /// Findings left out because a baseline lists them.
    pub known: Option<usize>,
    /// `None` when no gate was evaluated, otherwise the conditions that failed.
    pub gate: Option<Vec<String>>,
}

impl Summary {
    /// Counts of `findings` by level and file; everything else is left empty.
    #[must_use]
    pub fn of<'a>(findings: impl IntoIterator<Item = &'a Finding>) -> Self {
        Self::counting(findings)
    }

    /// [`Summary::of`] for findings given one by one, in the order of a report.
    #[must_use]
    pub fn counting<'a>(findings: impl IntoIterator<Item = &'a Finding>) -> Self {
        let mut summary = Self::default();
        let mut last: Option<&str> = None;
        for finding in findings {
            match finding.severity {
                Severity::Error => summary.errors += 1,
                Severity::Warning => summary.warnings += 1,
                Severity::Note => summary.notes += 1,
            }
            // Paths that follow each other are one file, as in a sorted report.
            if last != Some(finding.path.as_str()) {
                summary.files += 1;
                last = Some(&finding.path);
            }
        }
        summary
    }

    #[must_use]
    pub fn total(&self) -> usize {
        self.errors + self.warnings + self.notes
    }

    /// Whether the gate passed; true when there was none.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.gate.as_ref().is_none_or(Vec::is_empty)
    }

    /// The summary as one line, starting with `tx0:`.
    #[must_use]
    pub fn line(&self) -> String {
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut out = String::from("tx0: ");
        if self.total() == 0 {
            out.push_str("no findings");
        } else {
            let levels: Vec<String> = [
                (self.errors, "error", "errors"),
                (self.warnings, "warning", "warnings"),
                (self.notes, "note", "notes"),
            ]
            .into_iter()
            .filter(|(n, ..)| *n > 0)
            .map(|(n, one, many)| plural(n, one, many))
            .collect();
            let _ = write!(
                out,
                "{} ({}) in {}",
                plural(self.total(), "finding", "findings"),
                levels.join(", "),
                plural(self.files, "file", "files")
            );
        }
        if let (Some(new), Some(fixed)) = (self.new, self.fixed) {
            let _ = write!(out, "; since the last run {new} new, {fixed} fixed");
        }
        if let Some(known) = self.known.filter(|n| *n > 0) {
            let _ = write!(out, "; {known} more in the baseline");
        }
        if self.omitted > 0 {
            let _ = write!(out, "; {} not shown (--max-findings {})", self.omitted, self.limit);
        }
        match &self.gate {
            None => {}
            Some(failed) if failed.is_empty() => out.push_str("; gate passed"),
            Some(failed) => {
                let _ = write!(out, "; gate failed: {}", failed.join(", "));
            }
        }
        out
    }
}

/// How a finding relates to the previous run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    New,
    Open,
}

impl Status {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Open => "open",
        }
    }
}

/// A finding of the previous run that is no longer reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone {
    pub id: String,
    pub rule: String,
    pub path: String,
    /// One-based.
    pub line: u32,
    pub column: u32,
    pub message: String,
}

/// What the agent format shows.
#[derive(Clone, Copy, Debug)]
pub struct AgentReport<'a> {
    pub summary: &'a Summary,
    /// Sorted by path, as [`crate::sort_findings`] leaves them.
    pub findings: &'a [Finding],
    /// The id of each finding.
    pub ids: &'a [String],
    /// The status of each finding, when compared with a previous run.
    pub status: Option<&'a [Status]>,
    pub gone: &'a [Gone],
    pub sources: &'a dyn SourceTexts,
}

/// [`AgentReport`] with findings and ids by reference, for [`write_agent`].
#[derive(Clone, Copy, Debug)]
pub struct AgentRefs<'a> {
    pub summary: &'a Summary,
    /// Sorted by path, as [`crate::sort_findings`] leaves them.
    pub findings: &'a [&'a Finding],
    /// The id of each finding.
    pub ids: &'a [&'a str],
    /// The status of each finding, when compared with a previous run.
    pub status: Option<&'a [Status]>,
    pub gone: &'a [Gone],
    pub sources: &'a dyn SourceTexts,
}

/// Writes the report in the agent format.
#[must_use]
pub fn agent(report: &AgentReport<'_>) -> String {
    let findings: Vec<&Finding> = report.findings.iter().collect();
    let ids: Vec<&str> = report.ids.iter().map(String::as_str).collect();
    let refs = AgentRefs {
        summary: report.summary,
        findings: &findings,
        ids: &ids,
        status: report.status,
        gone: report.gone,
        sources: report.sources,
    };
    let mut out = String::new();
    let _ = write_agent(&mut out, &refs);
    out
}

/// [`agent`], written to `out`.
///
/// # Errors
///
/// Errors of `out`.
pub fn write_agent(out: &mut dyn fmt::Write, report: &AgentRefs<'_>) -> fmt::Result {
    out.write_str(&report.summary.line())?;
    out.write_char('\n')?;
    let mut cache = Current::default();
    let mut current: Option<&str> = None;
    for (i, finding) in report.findings.iter().enumerate() {
        if current != Some(finding.path.as_str()) {
            out.write_str(&finding.path)?;
            out.write_char('\n')?;
            current = Some(&finding.path);
        }
        locate(report.sources, &mut cache, &finding.path);
        let status = report.status.and_then(|s| s.get(i)).map_or("", |s| match s {
            Status::New => "new ",
            Status::Open => "",
        });
        let id = report.ids.get(i).copied().unwrap_or("");
        finding_block(out, finding, id, status, cache.get(finding.path.as_str()))?;
    }
    if !report.gone.is_empty() {
        out.write_str("fixed since the last run:\n")?;
        for gone in report.gone {
            writeln!(
                out,
                "  {} {}:{}:{} {} {}",
                gone.id,
                gone.path,
                gone.line,
                gone.column,
                gone.rule,
                one_line(&gone.message)
            )?;
        }
    }
    if !report.findings.is_empty() {
        let fixable = report.findings.iter().any(|f| f.fix.is_some());
        let fix = if fixable { "tx0 fix --finding ID | " } else { "" };
        writeln!(out, "next: {fix}tx0 explain ID | tx0 suppress ID --reason TEXT")?;
    }
    Ok(())
}

/// One finding: the header line, the excerpt, labels, notes and the fix.
pub(crate) fn finding_block(
    out: &mut dyn fmt::Write,
    finding: &Finding,
    id: &str,
    status: &str,
    located: Option<&Located<'_>>,
) -> fmt::Result {
    let start = located.map(|l| l.index.position(&l.text, finding.span.start));
    let (line, column) = start.map_or((0, 0), |p| (p.line + 1, p.column_utf8 + 1));
    writeln!(
        out,
        "  {status}{id} {line}:{column} {} {} {}",
        finding.severity,
        finding.rule,
        one_line(&finding.message)
    )?;
    if let Some((number, text, marker)) = located.and_then(|l| excerpt(l, finding.span)) {
        let width = number.to_string().len();
        writeln!(out, "    {number} | {text}")?;
        writeln!(out, "    {:width$} | {marker}", "")?;
    }
    for label in &finding.labels {
        let at = located.map_or((0, 0), |l| {
            let p = position_of(l, label.span.start);
            (p.0, p.1)
        });
        writeln!(out, "    see {}:{}: {}", at.0, at.1, one_line(&label.message))?;
    }
    for note in &finding.notes {
        writeln!(out, "    note: {}", one_line(note))?;
    }
    if let Some(fix) = &finding.fix {
        writeln!(out, "    fix ({}): {}", fix.applicability.as_str(), one_line(&fix.description))?;
        if let Some(diff) = located.and_then(|l| edit_hunks_indexed(&l.text, &l.index, &fix.edits, 0).ok()) {
            if diff.lines().any(|line| line.chars().count() > DIFF_LINE_LIMIT) {
                writeln!(out, "    (lines too long to show; tx0 fix --finding {id} --dry-run --diff)")?;
            } else {
                for line in diff.lines() {
                    writeln!(out, "    {line}")?;
                }
            }
        }
    }
    Ok(())
}

fn position_of(located: &Located<'_>, offset: u32) -> (u32, u32) {
    let p = located.index.position(&located.text, offset);
    (p.line + 1, p.column_utf8 + 1)
}

/// Messages and notes are single lines in this format.
fn one_line(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains(['\n', '\r']) {
        std::borrow::Cow::Owned(
            text.split(['\n', '\r']).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "),
        )
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// The one-based line number, the line as it is (or a window of it), and a marker line
/// whose whitespace before the caret repeats the line's own tabs and spaces.
fn excerpt(located: &Located<'_>, span: Span) -> Option<(u32, String, String)> {
    excerpt_in(&located.text, &located.index, span)
}

/// The line `span` starts on, as the agent format shows it under a finding: the line as it
/// is, or a window of it around the span when it is long, with `...` where it is cut.
#[must_use]
pub fn source_line(text: &str, index: &LineIndex, span: Span) -> Option<String> {
    excerpt_in(text, index, span).map(|(_, line, _)| line)
}

fn excerpt_in(text: &str, index: &LineIndex, span: Span) -> Option<(u32, String, String)> {
    let (line_number, _) = index.line_column(span.start);
    let (line_start, line_end) = index.line_range(line_number)?;
    let whole = text.get(line_start as usize..line_end as usize)?;
    let whole = whole.strip_suffix('\r').unwrap_or(whole);
    let from = (span.start.max(line_start) - line_start) as usize;
    let to =
        (span.end.min(line_start + u32::try_from(whole.len()).ok()?).max(line_start) - line_start) as usize;
    // Only the bytes around the finding are looked at, so that a line of megabytes costs no
    // more than a short one; a window of characters always fits in them.
    let (lo, hi) = crate::render::clip(whole, from, 4 * 4 * LINE_WINDOW);
    let line = whole.get(lo..hi)?;
    let (from, to) = (from - lo, to.min(hi).max(lo) - lo);
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let char_at = |byte: usize| chars.partition_point(|(i, _)| *i < byte);
    let (first, last) = (char_at(from), char_at(to.max(from)));
    // A window of LINE_WINDOW characters, starting a little before the finding.
    let (window_start, window_end) = if chars.len() > LINE_WINDOW {
        let window_start = first.saturating_sub(LINE_WINDOW / 4).min(chars.len() - LINE_WINDOW);
        (window_start, window_start + LINE_WINDOW)
    } else {
        (0, chars.len())
    };
    let byte = |c: usize| chars.get(c).map_or(line.len(), |(i, _)| *i);
    let mut shown = String::new();
    let mut marker = String::new();
    if window_start > 0 || lo > 0 {
        shown.push_str("...");
        marker.push_str("   ");
    }
    shown.push_str(&line[byte(window_start)..byte(window_end)]);
    if window_end < chars.len() || hi < whole.len() {
        shown.push_str("...");
    }
    for &(_, c) in &chars[window_start..first.max(window_start)] {
        marker.push(if c == '\t' { '\t' } else { ' ' });
    }
    let carets = last.min(window_end).saturating_sub(first.max(window_start)).max(1);
    marker.push_str(&"^".repeat(carets));
    Some((line_number + 1, shown, marker))
}

/// One finding in the agent format, without the summary and the path line.
#[must_use]
pub fn agent_finding(finding: &Finding, id: &str, sources: &dyn SourceTexts) -> String {
    let mut cache = Current::default();
    locate(sources, &mut cache, &finding.path);
    let mut out = String::new();
    let _ = finding_block(&mut out, finding, id, "", cache.get(finding.path.as_str()));
    out
}
