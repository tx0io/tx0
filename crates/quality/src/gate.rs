//! The quality gate: conditions on new code and on the whole tree, evaluated on findings,
//! metrics, duplication and coverage, with a report for people, for agents and as JSON.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tx0_config::{Conditions, Gate};
use tx0_coverage::{Count, Mapped};
use tx0_json::Value;
use tx0_metrics::TokenStream;

use crate::coverage::ranges_text;
use crate::duplication::Duplication;
use crate::{Measured, NewLines, contains, hundredths, percent};
use tx0_json::build::{array, num, obj, percent as percent_value, text};

/// Findings by level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub errors: u64,
    pub warnings: u64,
    pub notes: u64,
}

impl Counts {
    #[must_use]
    pub fn total(&self) -> u64 {
        self.errors + self.warnings + self.notes
    }
}

/// Some of the findings a condition counts, one line each, by level: what makes a
/// condition on findings fail.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    /// What the counts are made of, such as `every finding of the tree`.
    pub what: String,
}

/// Findings a failing condition lists, at most.
pub const LISTED: usize = 10;

/// New code: what changed since a revision, and its token streams for counting the lines
/// of code among the changed lines.
#[derive(Debug)]
pub struct NewCode<'a> {
    /// The revision, as given.
    pub since: &'a str,
    pub lines: &'a NewLines,
    /// Token streams of the changed files that are measured, by path.
    pub tokens: &'a BTreeMap<String, TokenStream>,
    /// Findings that are new.
    pub findings: Counts,
    /// Some of them.
    pub listed: &'a Listed,
}

/// Everything the gate looks at.
#[derive(Debug)]
pub struct Inputs<'a> {
    pub gate: &'a Gate,
    /// All findings of the tree.
    pub findings: Counts,
    /// Some of them.
    pub listed: &'a Listed,
    pub measured: &'a Measured,
    pub duplication: &'a Duplication,
    pub coverage: Option<&'a Mapped>,
    pub new: Option<NewCode<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    New,
    Overall,
}

impl Scope {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Overall => "overall",
        }
    }
}

/// A value of a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Count(u64),
    /// Hundredths of a percent.
    Percent(u64),
}

impl Measure {
    fn text(self) -> String {
        match self {
            Self::Count(n) => n.to_string(),
            Self::Percent(h) => percent(h),
        }
    }

    fn value(self) -> Value {
        match self {
            Self::Count(n) => num(n),
            Self::Percent(h) => percent_value(h),
        }
    }
}

/// One condition and how it came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    pub scope: Scope,
    /// `errors`, `warnings`, `notes`, `findings`, `duplication`, `complexity` or `coverage`.
    pub name: &'static str,
    /// `None` when there is nothing to measure, such as coverage of no coverable new lines.
    pub actual: Option<Measure>,
    pub limit: Measure,
    /// Whether the limit is a minimum (coverage) rather than a maximum.
    pub minimum: bool,
    pub passed: bool,
    /// What the actual value was measured on, such as `12 of 16 lines`.
    pub detail: String,
    /// What makes the condition fail, for agents: functions, lines or files.
    pub offenders: Vec<String>,
}

impl Condition {
    /// Such as `new coverage 50% < 80%`.
    #[must_use]
    pub fn summary(&self) -> String {
        let (scope, name, limit) = (self.scope.as_str(), self.name, self.limit.text());
        let Some(actual) = self.actual else { return format!("{scope} {name} n/a (limit {limit})") };
        let op = match (self.minimum, self.passed) {
            (true, true) => ">=",
            (true, false) => "<",
            (false, true) => "<=",
            (false, false) => ">",
        };
        format!("{scope} {name} {} {op} {limit}", actual.text())
    }
}

/// How the gate came out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub conditions: Vec<Condition>,
    /// Why some conditions were not evaluated.
    pub notes: Vec<String>,
    /// The revision new code is measured from.
    pub since: Option<String>,
    /// Changed files and lines, with `since`.
    pub new_files: usize,
    pub new_lines: u64,
}

impl Outcome {
    #[must_use]
    pub fn passed(&self) -> bool {
        self.conditions.iter().all(|c| c.passed)
    }

    #[must_use]
    pub fn failed(&self) -> Vec<&Condition> {
        self.conditions.iter().filter(|c| !c.passed).collect()
    }
}

/// Evaluates the gate.
#[must_use]
pub fn evaluate(inputs: &Inputs<'_>) -> Outcome {
    let gate = inputs.gate;
    let mut outcome =
        Outcome { since: inputs.new.as_ref().map(|n| n.since.to_owned()), ..Outcome::default() };
    // The limits of `[gate]` itself apply to what `tx0 check` reports with the same options:
    // new findings with a revision, all findings without. Without `[gate]`, any finding fails.
    let reported = inputs.new.as_ref().map_or(inputs.findings, |n| n.findings);
    let reported_listed = inputs.new.as_ref().map_or(inputs.listed, |n| n.listed);
    let reported_scope = if inputs.new.is_some() { Scope::New } else { Scope::Overall };
    let counts = if gate.at.is_none() {
        Conditions { findings: Some(0), ..Conditions::default() }
    } else {
        Conditions {
            errors: gate.errors,
            warnings: gate.warnings,
            notes: gate.notes,
            findings: gate.findings,
            ..Conditions::default()
        }
    };
    findings(&mut outcome, reported_scope, &counts, reported, reported_listed);
    overall(&mut outcome, inputs);
    match &inputs.new {
        Some(code) => new_code(&mut outcome, inputs, code),
        None if gate.new.any() => {
            outcome.notes.push("conditions on new code need --since or --changed".to_owned());
        }
        None => {}
    }
    outcome
}

/// The conditions on the whole tree.
fn overall(outcome: &mut Outcome, inputs: &Inputs<'_>) {
    let overall = &inputs.gate.overall;
    findings(outcome, Scope::Overall, overall, inputs.findings, inputs.listed);
    if let Some(limit) = overall.duplication {
        let d = inputs.duplication;
        let offenders = d
            .files
            .iter()
            .map(|f| (f.lines.len(), &f.path))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .rev()
            .take(10)
            .map(|(n, p)| format!("{p}: {n} duplicated lines"))
            .collect();
        push_max(
            outcome,
            Scope::Overall,
            "duplication",
            Some(Measure::Percent(d.density())),
            Measure::Percent(limit.into()),
            format!("{} of {} lines of code", d.duplicated, d.code),
            offenders,
        );
    }
    if let Some(limit) = overall.complexity {
        let functions =
            inputs.measured.files.iter().flat_map(|f| f.metrics.functions.iter().map(move |g| (f, g)));
        complexity(outcome, Scope::Overall, limit, functions);
    }
    if let Some(limit) = overall.coverage {
        let count = inputs.coverage.map(Mapped::total);
        let offenders = inputs.coverage.map_or_else(Vec::new, |c| {
            let mut worst: Vec<(u64, &String, Count)> = c
                .files
                .iter()
                .map(|(p, lines)| {
                    let count = Count::of(lines, |_| true);
                    (hundredths(count.covered, count.coverable), p, count)
                })
                .filter(|(_, _, c)| c.covered < c.coverable)
                .collect();
            worst.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
            worst
                .into_iter()
                .take(10)
                .map(|(h, p, c)| format!("{p}: {} ({} of {} lines)", percent(h), c.covered, c.coverable))
                .collect()
        });
        coverage(outcome, Scope::Overall, limit, count, inputs.coverage.is_some(), offenders);
    }
}

/// The conditions on new code.
fn new_code(outcome: &mut Outcome, inputs: &Inputs<'_>, code: &NewCode<'_>) {
    let new = &inputs.gate.new;
    // Only files that are measured count as new code; a changed README is not.
    let measured_new = code.lines.iter().filter(|(path, _)| inputs.measured.file(path).is_some());
    for (_, ranges) in measured_new {
        outcome.new_files += 1;
        outcome.new_lines += ranges.iter().map(|&(s, e)| u64::from(e - s + 1)).sum::<u64>();
    }
    findings(outcome, Scope::New, new, code.findings, code.listed);
    if let Some(limit) = new.duplication {
        let (mut lines, mut duplicated) = (0u64, 0u64);
        let mut offenders = Vec::new();
        for (path, ranges) in code.lines {
            let Some(stream) = code.tokens.get(path) else { continue };
            let mut code_lines: Vec<u32> =
                stream.lines.iter().copied().filter(|l| contains(ranges, *l)).collect();
            code_lines.dedup();
            let dup = inputs.duplication.lines_of(path);
            let here = code_lines.iter().filter(|l| dup.binary_search(l).is_ok()).count() as u64;
            lines += code_lines.len() as u64;
            duplicated += here;
            if here > 0 {
                offenders.push(format!("{path}: {here} new duplicated lines"));
            }
        }
        push_max(
            outcome,
            Scope::New,
            "duplication",
            Some(Measure::Percent(hundredths(duplicated, lines))),
            Measure::Percent(limit.into()),
            format!("{duplicated} of {lines} new lines of code"),
            offenders,
        );
    }
    if let Some(limit) = new.complexity {
        // Functions that new lines touch.
        let functions = inputs.measured.files.iter().flat_map(|f| {
            let ranges = code.lines.get(&f.path);
            f.metrics
                .functions
                .iter()
                .filter(move |g| {
                    ranges.is_some_and(|r| {
                        let i = r.partition_point(|&(_, end)| end < g.line);
                        r.get(i).is_some_and(|&(start, _)| start <= g.end_line)
                    })
                })
                .map(move |g| (f, g))
        });
        complexity(outcome, Scope::New, limit, functions);
    }
    if let Some(limit) = new.coverage {
        let mut count = Count::default();
        let mut offenders = Vec::new();
        if let Some(mapped) = inputs.coverage {
            for (path, ranges) in code.lines {
                let Some(lines) = mapped.files.get(path) else { continue };
                count.add(Count::of(lines, |l| contains(ranges, l)));
                let missed: Vec<u32> = lines
                    .iter()
                    .filter(|(l, h)| **h == 0 && contains(ranges, **l))
                    .map(|(l, _)| *l)
                    .collect();
                if !missed.is_empty() && offenders.len() < 20 {
                    offenders.push(format!("{path}: lines {} not covered", ranges_text(&missed)));
                }
            }
        }
        let measured = inputs.coverage.map(|_| count).filter(|c| c.coverable > 0);
        coverage(outcome, Scope::New, limit, measured, inputs.coverage.is_some(), offenders);
    }
}

fn findings(outcome: &mut Outcome, scope: Scope, conditions: &Conditions, counts: Counts, listed: &Listed) {
    let all: Vec<String> =
        listed.errors.iter().chain(&listed.warnings).chain(&listed.notes).take(LISTED).cloned().collect();
    for (name, limit, count, offenders) in [
        ("errors", conditions.errors, counts.errors, &listed.errors),
        ("warnings", conditions.warnings, counts.warnings, &listed.warnings),
        ("notes", conditions.notes, counts.notes, &listed.notes),
        ("findings", conditions.findings, counts.total(), &all),
    ] {
        if let Some(limit) = limit {
            // What was counted is said where it matters: when the count is over the limit.
            let detail = if count > limit { listed.what.clone() } else { String::new() };
            let mut offenders = offenders.clone();
            let more = count.saturating_sub(offenders.len() as u64);
            if more > 0 && !offenders.is_empty() {
                offenders.push(format!("and {more} more"));
            }
            push_max(
                outcome,
                scope,
                name,
                Some(Measure::Count(count)),
                Measure::Count(limit),
                detail,
                offenders,
            );
        }
    }
}

fn push_max(
    outcome: &mut Outcome,
    scope: Scope,
    name: &'static str,
    actual: Option<Measure>,
    limit: Measure,
    detail: String,
    offenders: Vec<String>,
) {
    let passed = match (actual, limit) {
        (Some(Measure::Count(a)), Measure::Count(l)) | (Some(Measure::Percent(a)), Measure::Percent(l)) => {
            a <= l
        }
        _ => true,
    };
    let offenders = if passed { Vec::new() } else { offenders };
    outcome.conditions.push(Condition {
        scope,
        name,
        actual,
        limit,
        minimum: false,
        passed,
        detail,
        offenders,
    });
}

fn complexity<'m>(
    outcome: &mut Outcome,
    scope: Scope,
    limit: u32,
    functions: impl Iterator<Item = (&'m crate::MeasuredFile, &'m tx0_metrics::Function)>,
) {
    let mut over: Vec<(u32, String)> = Vec::new();
    let mut highest = 0;
    let mut count = 0usize;
    for (file, f) in functions {
        count += 1;
        highest = highest.max(f.complexity);
        if f.complexity > limit {
            over.push((
                f.complexity,
                format!("{}:{} {} has complexity {}", file.path, f.line, f.name, f.complexity),
            ));
        }
    }
    over.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let detail = format!("highest of {count} functions");
    let offenders = over.into_iter().take(10).map(|(_, s)| s).collect();
    push_max(
        outcome,
        scope,
        "complexity",
        Some(Measure::Count(highest.into())),
        Measure::Count(limit.into()),
        detail,
        offenders,
    );
}

fn coverage(
    outcome: &mut Outcome,
    scope: Scope,
    limit: u32,
    count: Option<Count>,
    have_report: bool,
    offenders: Vec<String>,
) {
    let limit = Measure::Percent(limit.into());
    let (actual, passed, detail) = match count {
        Some(c) if c.coverable > 0 => {
            let h = hundredths(c.covered, c.coverable);
            let passed = Measure::Percent(h) == limit || matches!(limit, Measure::Percent(l) if h >= l);
            (Some(Measure::Percent(h)), passed, format!("{} of {} coverable lines", c.covered, c.coverable))
        }
        // No coverable lines in new code: nothing to cover.
        _ if have_report && scope == Scope::New => (None, true, "no coverable new lines".to_owned()),
        _ if have_report => (None, false, "the reports cover no file of the tree".to_owned()),
        _ => (None, false, "no coverage report; give one with --coverage or [coverage] reports".to_owned()),
    };
    let offenders = if passed { Vec::new() } else { offenders };
    outcome.conditions.push(Condition {
        scope,
        name: "coverage",
        actual,
        limit,
        minimum: true,
        passed,
        detail,
        offenders,
    });
}

fn verdict(outcome: &Outcome) -> String {
    let failed = outcome.failed().len();
    if failed == 0 {
        format!("gate passed: {} conditions", outcome.conditions.len())
    } else {
        format!("gate failed: {failed} of {} conditions", outcome.conditions.len())
    }
}

/// The report for people.
#[must_use]
pub fn human(outcome: &Outcome) -> String {
    let mut out = String::new();
    for scope in [Scope::New, Scope::Overall] {
        let conditions: Vec<&Condition> = outcome.conditions.iter().filter(|c| c.scope == scope).collect();
        if conditions.is_empty() {
            continue;
        }
        match (scope, &outcome.since) {
            (Scope::New, Some(since)) => {
                let _ = writeln!(
                    out,
                    "new code since {since}: {} {} in {} {}",
                    outcome.new_lines,
                    if outcome.new_lines == 1 { "line" } else { "lines" },
                    outcome.new_files,
                    if outcome.new_files == 1 { "file" } else { "files" }
                );
            }
            (Scope::New, None) => out.push_str("new code:\n"),
            (Scope::Overall, _) => out.push_str("overall:\n"),
        }
        for c in conditions {
            let mark = if c.passed { "ok  " } else { "FAIL" };
            let detail = if c.detail.is_empty() { String::new() } else { format!("  ({})", c.detail) };
            let _ = writeln!(out, "  {mark}  {}{detail}", c.summary());
            for offender in &c.offenders {
                let _ = writeln!(out, "          {offender}");
            }
        }
    }
    for note in &outcome.notes {
        let _ = writeln!(out, "note: {note}");
    }
    out.push_str(&verdict(outcome));
    out.push('\n');
    out
}

/// The compact report for agents: the verdict with the failed conditions first, then what
/// makes each fail.
#[must_use]
pub fn agent(outcome: &Outcome) -> String {
    let failed = outcome.failed();
    let mut out = format!("tx0 gate: {}", verdict(outcome).trim_start_matches("gate "));
    if !failed.is_empty() {
        out.push_str("; ");
        out.push_str(&failed.iter().map(|c| c.summary()).collect::<Vec<_>>().join("; "));
    }
    out.push('\n');
    for c in &failed {
        for offender in &c.offenders {
            let _ = writeln!(out, "  {}: {offender}", c.name);
        }
    }
    for note in &outcome.notes {
        let _ = writeln!(out, "note: {note}");
    }
    if failed.iter().any(|c| matches!(c.name, "errors" | "warnings" | "notes" | "findings")) {
        let since = outcome.since.as_deref().map_or(String::new(), |s| format!(" --since {s}"));
        let _ = writeln!(out, "next: tx0 check{since} --format agent");
    }
    out
}

/// The report as JSON.
#[must_use]
pub fn value(outcome: &Outcome) -> Value {
    let conditions = outcome.conditions.iter().map(|c| {
        obj(vec![
            ("scope", text(c.scope.as_str())),
            ("name", text(c.name)),
            ("actual", c.actual.map_or(Value::Null, Measure::value)),
            ("limit", c.limit.value()),
            ("kind", text(if c.minimum { "minimum" } else { "maximum" })),
            ("passed", Value::Bool(c.passed)),
            ("detail", text(&c.detail)),
            ("offenders", array(c.offenders.iter().map(|o| text(o)))),
        ])
    });
    let mut members = vec![("passed", Value::Bool(outcome.passed())), ("conditions", array(conditions))];
    members.push(("since", outcome.since.as_deref().map_or(Value::Null, text)));
    if outcome.since.is_some() {
        members.push((
            "new_code",
            obj(vec![("files", num(outcome.new_files as u64)), ("lines", num(outcome.new_lines))]),
        ));
    }
    members.push(("notes", array(outcome.notes.iter().map(|n| text(n)))));
    obj(members)
}
