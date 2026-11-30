//! Suppressions written in comments, and baselines of known findings.
//!
//! A suppression is a comment of the form
//!
//! ```text
//! tx0: ignore[tx0/go:unchecked-error] reason="close of a read-only file" until=2027-03-01
//! tx0: ignore-file[tx0/go:*] reason="generated code"
//! ```
//!
//! `ignore` applies to the line of the comment when code precedes it on that line, and to
//! the next line otherwise; other comments, alone or in braces as `{/* ... */}` in JSX, are
//! not code. `ignore-file` applies to the whole file. A suppression names one rule or
//! several, separated by commas, each exactly or with `*` after the package, and suppresses
//! only the rules it names. Every suppression needs a reason; `until` makes it expire,
//! measured against a date the caller passes in, so results never depend on the clock.
//! Suppressions that are missing a reason, have expired or no longer match anything are
//! reported, so they cannot pile up unnoticed.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use tx0_fingerprint::Fingerprint;

use crate::{Finding, LineIndex, Span};

/// A calendar date, compared as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl Date {
    /// Parses `YYYY-MM-DD` and checks that the day exists.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let number = |range: std::ops::Range<usize>| -> Option<u16> {
            let part = text.get(range)?;
            part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse().ok())?
        };
        let (year, month, day) =
            (number(0..4)?, u8::try_from(number(5..7)?).ok()?, u8::try_from(number(8..10)?).ok()?);
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        (1..=days).contains(&day).then_some(Self { year, month, day })
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reach {
    Line(u32),
    File,
}

/// A parsed suppression comment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Directive {
    pub rules: Vec<String>,
    pub reason: Option<String>,
    pub until: Option<Date>,
    pub reach: Reach,
    /// The comment it was written in.
    pub span: Span,
}

/// Something wrong with a suppression. These are reported like findings.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    Malformed { span: Span, message: String },
    MissingReason { span: Span },
    Expired { span: Span, until: Date },
    Unused { span: Span },
}

/// A comment as a language pack hands it over: its span and its text without the comment
/// markers.
#[derive(Clone, Copy, Debug)]
pub struct Comment<'a> {
    pub span: Span,
    pub text: &'a str,
}

/// Reads the suppressions in a file's comments. Comments that are not suppressions are
/// skipped; suppressions that cannot be read are returned as problems.
#[must_use]
pub fn directives(comments: &[Comment<'_>], text: &str, lines: &LineIndex) -> (Vec<Directive>, Vec<Problem>) {
    let mut found = Vec::new();
    let mut problems = Vec::new();
    for comment in comments {
        let body = comment.text.trim();
        let Some(rest) = body.strip_prefix("tx0:") else { continue };
        let rest = rest.trim_start();
        // Text after `tx0:` with neither `ignore` nor a rule list is not a suppression: the
        // markers `<!-- tx0:begin -->` and `<!-- tx0:end -->` that `tx0 setup` writes around
        // its block in AGENTS.md and CLAUDE.md, or a note such as `tx0: run before a commit`.
        // A misspelled suppression still has its `[`, and is reported.
        if !rest.starts_with("ignore") && !rest.contains('[') {
            continue;
        }
        match parse(rest) {
            Ok((file_wide, rules, reason, until)) => {
                let reach = if file_wide {
                    Reach::File
                } else {
                    let (line, _) = lines.line_column(comment.span.start);
                    if alone(comment.span, comments, text, lines) {
                        Reach::Line(line + 1)
                    } else {
                        Reach::Line(line)
                    }
                };
                if reason.is_none() {
                    problems.push(Problem::MissingReason { span: comment.span });
                }
                found.push(Directive { rules, reason, until, reach, span: comment.span });
            }
            Err(message) => problems.push(Problem::Malformed { span: comment.span, message }),
        }
    }
    (found, problems)
}

/// Whether a comment has no code before it on its line: only whitespace and other comments,
/// each alone or in braces, as `{/* ... */}` among the children of a JSX element. Such a
/// comment is about the next line. A comment after `{` is so only when the brace closes
/// right after it, so the first line of a block, `{ // ...`, keeps its comment.
fn alone(span: Span, comments: &[Comment<'_>], text: &str, lines: &LineIndex) -> bool {
    let line = lines.line_column(span.start).0;
    let start = lines.line_range(line).map_or(0, |(start, _)| start);
    let end = lines.line_range(lines.line_column(span.end).0).map_or(0, |(_, end)| end).max(span.end);
    // The comments from the start of the line on, in text order as `comments` is.
    let from = comments.partition_point(|c| c.span.end <= start);
    let mut others = comments[from..].iter().map(|c| c.span).take_while(|c| c.start < end).peekable();
    let (mut at, mut braced, mut inside) = (start, false, false);
    while at < end {
        if let Some(c) = others.peek().copied()
            && c.start <= at
        {
            others.next();
            at = at.max(c.end);
            inside |= braced;
            continue;
        }
        if at >= span.start && !braced {
            return true;
        }
        let Some(ch) = text.get(at as usize..).and_then(|rest| rest.chars().next()) else { break };
        match ch {
            '{' if !braced && at < span.start => (braced, inside) = (true, false),
            '}' if braced && inside => braced = false,
            c if c.is_whitespace() && c != '\n' => {}
            _ => return false,
        }
        at += u32::try_from(ch.len_utf8()).unwrap_or(1);
    }
    at >= span.start && !braced
}

type Parsed = (bool, Vec<String>, Option<String>, Option<Date>);

fn parse(text: &str) -> Result<Parsed, String> {
    let (file_wide, rest) = if let Some(rest) = text.strip_prefix("ignore-file[") {
        (true, rest)
    } else if let Some(rest) = text.strip_prefix("ignore[") {
        (false, rest)
    } else {
        return Err("expected `ignore[...]` or `ignore-file[...]`".into());
    };
    let (list, mut rest) = rest.split_once(']').ok_or("the rule list is not closed with `]`")?;
    let rules: Vec<String> =
        list.split(',').map(str::trim).filter(|r| !r.is_empty()).map(str::to_owned).collect();
    if rules.is_empty() {
        return Err("name at least one rule".into());
    }
    if rules.iter().any(|r| r == "*") {
        return Err(if file_wide {
            "`*` is not a rule id: name the rules, or a package as `namespace/package:*`".into()
        } else {
            "`*` is not a rule id: name the rules, or a package as `namespace/package:*`; \
             `ignore-file[...]` suppresses them in the whole file"
                .into()
        });
    }
    if let Some(bad) = rules.iter().find(|r| !valid_pattern(r)) {
        return Err(format!(
            "`{bad}` is not a rule id such as `namespace/package:rule` or `namespace/package:*`"
        ));
    }
    let (mut reason, mut until) = (None, None);
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        if let Some(value) = rest.strip_prefix("reason=\"") {
            let (value, after) = value.split_once('"').ok_or("the reason is not closed with `\"`")?;
            if reason.replace(value.trim().to_owned()).is_some() {
                return Err("the reason is given twice".into());
            }
            rest = after;
        } else if let Some(value) = rest.strip_prefix("until=") {
            let end = value.find(char::is_whitespace).unwrap_or(value.len());
            let date = Date::parse(&value[..end]).ok_or("`until` needs a date written as YYYY-MM-DD")?;
            if until.replace(date).is_some() {
                return Err("`until` is given twice".into());
            }
            rest = &value[end..];
        } else {
            return Err(format!("unexpected `{}`", rest.split_whitespace().next().unwrap_or(rest)));
        }
    }
    Ok((file_wide, rules, reason.filter(|r| !r.is_empty()), until))
}

fn valid_pattern(rule: &str) -> bool {
    let Some((package, name)) = rule.split_once(':') else { return false };
    let part =
        |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let package_ok = package.split_once('/').is_some_and(|(ns, pkg)| part(ns) && part(pkg));
    package_ok && (name == "*" || part(name))
}

/// Whether the rule pattern of a suppression, an id or a prefix ending in `*`, matches `rule`.
#[must_use]
pub fn matches(pattern: &str, rule: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => rule.starts_with(prefix),
        None => pattern == rule,
    }
}

/// The findings that remain after suppressions, those suppressed, and the problems with the
/// suppressions themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub kept: Vec<Finding>,
    pub suppressed: Vec<Finding>,
    pub problems: Vec<Problem>,
}

/// Applies the suppressions of one file to its findings.
#[must_use]
pub fn apply(findings: Vec<Finding>, directives: &[Directive], lines: &LineIndex, today: Date) -> Outcome {
    let at: Vec<u32> = findings.iter().map(|f| lines.line_column(f.span.start).0).collect();
    apply_at(findings, &at, &[], directives, today)
}

/// Like [`apply`], with the zero-based line of each finding given instead of the line index, so
/// stored findings can be filtered again without reading their file. `starts` gives, by
/// finding index in ascending order, a second line whose suppressions also cover the finding:
/// the first line of a token over several lines that holds it, such as a raw string.
///
/// # Panics
///
/// If `lines` does not have one entry per finding.
#[must_use]
pub fn apply_at(
    findings: Vec<Finding>,
    lines: &[u32],
    starts: &[(u32, u32)],
    directives: &[Directive],
    today: Date,
) -> Outcome {
    apply_where_run(findings, lines, starts, directives, today, &|_| true)
}

/// Like [`apply_at`], for a check in which not every rule ran: `ran` says whether a pattern
/// of a suppression names a rule that ran on the file, or no known rule at all. A
/// suppression none of whose rules ran is not reported as matching no finding, since that
/// check could not have found one; another check, with another tier or profile, may.
///
/// # Panics
///
/// If `lines` does not have one entry per finding.
#[must_use]
pub fn apply_where_run(
    findings: Vec<Finding>,
    lines: &[u32],
    starts: &[(u32, u32)],
    directives: &[Directive],
    today: Date,
    ran: &dyn Fn(&str) -> bool,
) -> Outcome {
    assert_eq!(findings.len(), lines.len(), "one line per finding");
    let mut outcome = Outcome::default();
    let active: Vec<bool> = directives.iter().map(|d| d.until.is_none_or(|until| today <= until)).collect();
    let mut used = vec![false; directives.len()];
    // The active directives that can apply to a line: those of the whole file, and those of
    // each line, ordered by line. Candidates are tried in the order of `directives`.
    let mut file_wide = Vec::new();
    let mut by_line = Vec::new();
    for (i, d) in directives.iter().enumerate() {
        match d.reach {
            _ if !active[i] => {}
            Reach::File => file_wide.push(i),
            Reach::Line(line) => by_line.push((line, i)),
        }
    }
    by_line.sort_unstable();
    let mut starts = starts.iter().peekable();
    for (at, (finding, &line)) in findings.into_iter().zip(lines).enumerate() {
        while starts.next_if(|&&(i, _)| (i as usize) < at).is_some() {}
        let start = starts.next_if(|&&(i, _)| i as usize == at).map(|&(_, l)| l);
        let on = |line: u32| {
            let from = by_line.partition_point(|&(l, _)| l < line);
            (from, from + by_line[from..].partition_point(|&(l, _)| l == line))
        };
        let names = |i: usize| directives[i].rules.iter().any(|pattern| matches(pattern, &finding.rule));
        let (from, to) = on(line);
        let (mut wide, mut here) =
            (file_wide.iter().copied().peekable(), by_line[from..to].iter().map(|&(_, i)| i).peekable());
        let hit = std::iter::from_fn(|| match (wide.peek(), here.peek()) {
            (Some(&a), Some(&b)) if a < b => wide.next(),
            (Some(_), None) => wide.next(),
            _ => here.next(),
        })
        .find(|&i| names(i))
        .or_else(|| {
            let (from, to) = on(start.filter(|&s| s != line)?);
            by_line[from..to].iter().map(|&(_, i)| i).find(|&i| names(i))
        });
        match hit {
            Some(i) => {
                used[i] = true;
                outcome.suppressed.push(finding);
            }
            None => outcome.kept.push(finding),
        }
    }
    for (i, directive) in directives.iter().enumerate() {
        if let (false, Some(until)) = (active[i], directive.until) {
            outcome.problems.push(Problem::Expired { span: directive.span, until });
        } else if !used[i] && directive.rules.iter().any(|pattern| ran(pattern)) {
            outcome.problems.push(Problem::Unused { span: directive.span });
        }
    }
    outcome
}

/// Suppressions in `after` that `before` does not have, compared by what they say rather
/// than where they are, so moved code does not count as new. A suppression added by a
/// change is what a review should look at.
#[must_use]
pub fn added<'a>(before: &[Directive], after: &'a [Directive]) -> Vec<&'a Directive> {
    let key = |d: &Directive| (d.rules.clone(), d.reason.clone(), d.until, d.reach == Reach::File);
    let mut available: BTreeMap<_, usize> = BTreeMap::new();
    for d in before {
        *available.entry(key(d)).or_insert(0) += 1;
    }
    after
        .iter()
        .filter(|d| match available.get_mut(&key(d)) {
            Some(count) if *count > 0 => {
                *count -= 1;
                false
            }
            _ => true,
        })
        .collect()
}

/// Findings that are known and accepted for now, identified by rule and identity.
///
/// The file format is one `rule identity` pair per line, sorted, so a baseline diffs and
/// merges like any text file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Baseline {
    /// The rules of each identity, so that a finding is looked up without a copy of its
    /// rule.
    entries: BTreeMap<Fingerprint, BTreeSet<String>>,
}

impl Baseline {
    #[must_use]
    pub fn of(findings: &[Finding]) -> Self {
        let mut entries: BTreeMap<Fingerprint, BTreeSet<String>> = BTreeMap::new();
        for f in findings {
            let rules = entries.entry(f.identity).or_default();
            if !rules.contains(&f.rule) {
                rules.insert(f.rule.clone());
            }
        }
        Self { entries }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.values().map(BTreeSet::len).sum()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether the baseline lists a finding.
    #[must_use]
    pub fn contains(&self, finding: &Finding) -> bool {
        self.entries.get(&finding.identity).is_some_and(|rules| rules.contains(&finding.rule))
    }

    #[must_use]
    pub fn encode(&self) -> String {
        let mut sorted: Vec<(&str, &Fingerprint)> =
            self.entries.iter().flat_map(|(id, rules)| rules.iter().map(move |r| (r.as_str(), id))).collect();
        sorted.sort_unstable();
        let mut out = String::new();
        for (rule, identity) in sorted {
            out.push_str(rule);
            out.push(' ');
            out.push_str(&identity.to_hex());
            out.push('\n');
        }
        out
    }

    /// # Errors
    ///
    /// With the one-based number of the first line that is not `rule identity`.
    pub fn decode(text: &str) -> Result<Self, usize> {
        let mut entries: BTreeMap<Fingerprint, BTreeSet<String>> = BTreeMap::new();
        for (number, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let (rule, identity) = line
                .split_once(' ')
                .filter(|(rule, _)| valid_pattern(rule) && !rule.ends_with('*'))
                .and_then(|(rule, id)| Some((rule, Fingerprint::from_hex(id)?)))
                .ok_or(number + 1)?;
            entries.entry(identity).or_default().insert(rule.to_owned());
        }
        Ok(Self { entries })
    }

    /// Splits findings into new ones and those in the baseline, and counts the baseline
    /// entries that no longer occur.
    #[must_use]
    pub fn split(&self, findings: Vec<Finding>) -> (Vec<Finding>, Vec<Finding>, usize) {
        let (known, new): (Vec<Finding>, Vec<Finding>) = findings.into_iter().partition(|f| self.contains(f));
        let seen: BTreeSet<(&str, Fingerprint)> =
            known.iter().map(|f| (f.rule.as_str(), f.identity)).collect();
        let stale = self
            .entries
            .iter()
            .flat_map(|(id, rules)| rules.iter().map(move |r| (r.as_str(), *id)))
            .filter(|entry| !seen.contains(entry))
            .count();
        (new, known, stale)
    }
}
