//! What an agent introduced, as the hook and `check_changed` report it: the findings that
//! are new against the session's bases, without duplicates, ranked, and cut to a budget of
//! tokens with one line for the rest.
//!
//! Findings of at least the blocking certainty come first and send the agent back; the
//! others are hints. Within each group errors come before warnings and notes, more certain
//! before less, then the order of the report. Each finding is shown with its id, the line
//! and a marker, one line of why (its first note, else what its rule finds) and the fix as
//! a diff without context when it has one.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use tx0_check::Checker;
use tx0_diagnostics::{Finding, Severity, SourceTexts, Summary};

use crate::certainty::{self, Certainty};

/// Tokens a report of the hook may take by default.
pub(crate) const BUDGET: usize = 1500;

/// Labels shown per finding at most.
const LABELS: usize = 2;

/// Findings of one rule in one file shown before the others of the report.
const REPEATS: usize = 3;

/// Groups of findings not shown that are named on the line that counts them, at most.
const GROUPS: usize = 3;

/// A finding the agent introduced.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Item {
    /// Its index in the findings of the check.
    pub(crate) index: usize,
    pub(crate) certainty: Certainty,
    pub(crate) blocking: bool,
}

/// The introduced findings, ranked, and what was left out of them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Introduced {
    pub(crate) items: Vec<Item>,
    /// Findings of the checked files that the bases had already.
    pub(crate) existing: usize,
    /// Hints left out because they were shown before in the session.
    pub(crate) told: usize,
}

impl Introduced {
    /// The introduced findings among `findings`: those `is_new` says the bases did not have,
    /// once each, ranked.
    pub(crate) fn of(
        checker: &Checker,
        findings: &[Finding],
        is_new: impl Fn(&Finding) -> bool,
        block: Certainty,
    ) -> Self {
        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        let mut existing = 0;
        for (index, finding) in findings.iter().enumerate() {
            if !is_new(finding) {
                existing += 1;
                continue;
            }
            // The same finding twice, as two rules or two passes may give it.
            if !seen.insert((
                &finding.path,
                &finding.rule,
                finding.span.start,
                finding.span.end,
                &finding.message,
            )) {
                continue;
            }
            let certainty = certainty::of_rule(checker, &finding.rule).0;
            items.push(Item { index, certainty, blocking: certainty >= block });
        }
        items.sort_by_key(|item| {
            (
                !item.blocking,
                rank(findings[item.index].severity),
                std::cmp::Reverse(item.certainty),
                item.index,
            )
        });
        // Many findings of one rule in one file say the same thing: the first few are shown,
        // and the rest move behind the other findings of their group, where the budget
        // usually leaves them to the line that counts them.
        let mut seen: BTreeMap<(bool, &str, &str), usize> = BTreeMap::new();
        let repeated: Vec<bool> = items
            .iter()
            .map(|item| {
                let finding = &findings[item.index];
                let n = seen.entry((item.blocking, &finding.path, &finding.rule)).or_default();
                *n += 1;
                *n > REPEATS
            })
            .collect();
        let mut keyed: Vec<(bool, Item)> = repeated.into_iter().zip(items).collect();
        keyed.sort_by_key(|(repeated, item)| (!item.blocking, *repeated));
        let items = keyed.into_iter().map(|(_, item)| item).collect();
        Self { items, existing, told: 0 }
    }

    pub(crate) fn blocking(&self) -> usize {
        self.items.iter().filter(|i| i.blocking).count()
    }
}

const fn rank(severity: Severity) -> u8 {
    match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Note => 2,
    }
}

/// The line above the hints.
pub(crate) const HINTS_HEADER: &str = "hints (less certain rules, not blocking, also at level error):\n";

/// Tokens a text takes, estimated on the safe side: ids and code cut into short pieces.
pub(crate) fn tokens(text: &str) -> usize {
    text.chars().count().div_ceil(3)
}

/// A rendered report and which items it shows.
#[derive(Clone, Debug)]
pub(crate) struct Rendered {
    pub(crate) text: String,
    /// How many items, from the first, are shown.
    pub(crate) shown: usize,
}

/// Renders the items within `budget` tokens. The first item is shown whatever it costs; the
/// items that do not fit are counted on one line with the command that shows them all.
pub(crate) fn render(
    checker: &Checker,
    findings: &[Finding],
    ids: &[String],
    introduced: &Introduced,
    sources: &dyn SourceTexts,
    budget: usize,
    all_command: &str,
) -> Rendered {
    let blocking = introduced.blocking();
    let hints = introduced.items.len() - blocking;
    let new: Vec<&Finding> =
        introduced.items.iter().filter(|i| i.blocking).map(|i| &findings[i.index]).collect();
    let mut head = String::from("tx0: ");
    if blocking > 0 {
        let summary = Summary::of(new.iter().copied());
        let line = summary.line();
        let counts = line.strip_prefix("tx0: ").unwrap_or(&line);
        let _ = write!(head, "{}", counts.replacen("finding", "new problem", 1));
    } else {
        head.push_str("no new problems");
    }
    if hints > 0 {
        let _ = write!(head, "; {hints} {}", if hints == 1 { "hint" } else { "hints" });
    }
    if introduced.told > 0 {
        let _ = write!(
            head,
            "; {} {} shown before, not repeated",
            introduced.told,
            if introduced.told == 1 { "hint" } else { "hints" }
        );
    }
    if introduced.existing > 0 {
        let _ = write!(head, "; {} found before your changes, not shown", introduced.existing);
    }
    head.push('\n');
    let mut out = head;
    let mut used = tokens(&out);
    let mut shown = 0;
    let mut path: Option<&str> = None;
    let mut in_hints = false;
    // A fix shown with a finding is one the agent may apply by hand: none that does not parse.
    let broken = crate::fix::broken_fixes(
        checker.packs(),
        findings,
        introduced.items.iter().map(|i| i.index),
        |path| sources.text(path).map(std::borrow::Cow::into_owned),
    );
    let cleared: BTreeMap<usize, Finding> =
        broken.iter().map(|&at| (at, crate::fix::without_fix(&findings[at]))).collect();
    for item in &introduced.items {
        let finding = cleared.get(&item.index).unwrap_or(&findings[item.index]);
        let mut block = String::new();
        if !item.blocking && !in_hints {
            // The level says how much a problem matters, the certainty how sure the rule is:
            // an error of a less certain rule is a hint too, which the header says.
            block.push_str(HINTS_HEADER);
        }
        let same_file = path == Some(finding.path.as_str()) && (item.blocking || in_hints);
        if !same_file {
            block.push_str(&finding.path);
            block.push('\n');
        }
        block.push_str(&finding_text(checker, finding, &ids[item.index], sources));
        if shown > 0 && used + tokens(&block) > budget {
            break;
        }
        used += tokens(&block);
        out.push_str(&block);
        shown += 1;
        path = Some(&finding.path);
        in_hints = !item.blocking;
    }
    let rest = &introduced.items[shown..];
    if !rest.is_empty() {
        let summary = Summary::of(rest.iter().map(|i| &findings[i.index]));
        let _ = writeln!(out, "+ {} not shown ({}): {all_command}", rest.len(), levels(&summary));
        out.push_str(&groups(findings, rest, sources));
    }
    if !introduced.items.is_empty() {
        let fixable = introduced.items[..shown]
            .iter()
            .any(|i| findings[i.index].fix.is_some() && !broken.contains(&i.index));
        let fix = if fixable { "tx0 fix --finding ID | " } else { "" };
        let _ = writeln!(out, "next: {fix}tx0 explain ID | tx0 suppress ID --reason TEXT");
    }
    Rendered { text: out, shown }
}

/// The findings not shown that share a rule and a file, largest groups first, one line
/// each: `  80 x tx0/go:self-assignment in main.go, lines 2-81`.
fn groups(findings: &[Finding], rest: &[Item], sources: &dyn SourceTexts) -> String {
    let mut lines: BTreeMap<(&str, &str), Vec<u32>> = BTreeMap::new();
    // The positions of each file are made once.
    let mut positions: BTreeMap<&str, Option<tx0_diagnostics::Positions<'_>>> = BTreeMap::new();
    for item in rest {
        let finding = &findings[item.index];
        let table = positions.entry(&finding.path).or_insert_with(|| sources.positions(&finding.path));
        let line = table.as_ref().map_or(0, |p| p.line_column(finding.span.start).0 + 1);
        lines.entry((&finding.path, &finding.rule)).or_default().push(line);
    }
    let mut groups: Vec<((&str, &str), Vec<u32>)> = lines.into_iter().filter(|(_, l)| l.len() > 1).collect();
    groups.sort_by_key(|(key, lines)| (std::cmp::Reverse(lines.len()), *key));
    let mut text = String::new();
    for ((path, rule), lines) in groups.into_iter().take(GROUPS) {
        let (first, last) = (lines.iter().min().copied(), lines.iter().max().copied());
        let _ = write!(text, "  {} x {rule} in {path}", lines.len());
        match (first, last) {
            (Some(first), Some(last)) if first > 0 && first < last => {
                let _ = write!(text, ", lines {first}-{last}");
            }
            (Some(first), _) if first > 0 => {
                let _ = write!(text, ", line {first}");
            }
            _ => {}
        }
        text.push('\n');
    }
    text
}

/// The counts of a summary by level, such as `2 errors, 1 note`.
fn levels(summary: &Summary) -> String {
    [(summary.errors, "error"), (summary.warnings, "warning"), (summary.notes, "note")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, level)| format!("{n} {level}{}", if n == 1 { "" } else { "s" }))
        .collect::<Vec<_>>()
        .join(", ")
}

/// One finding: header, the line with a marker, one line of why, at most a few labels and
/// the fix.
pub(crate) fn finding_text(
    checker: &Checker,
    finding: &Finding,
    id: &str,
    sources: &dyn SourceTexts,
) -> String {
    let mut short = finding.clone();
    short.labels.truncate(LABELS);
    short.notes = vec![why(checker, finding)];
    let text = tx0_diagnostics::agent_finding(&short, id, sources);
    text.replacen("    note: ", "    why: ", 1)
}

/// One line of why: the first note of the finding, else what its rule finds.
pub(crate) fn why(checker: &Checker, finding: &Finding) -> String {
    let first = finding.notes.first().map(|n| n.split(['\n', '\r']).next().unwrap_or("").trim().to_owned());
    first.filter(|n| !n.is_empty()).unwrap_or_else(|| {
        checker.rule(&finding.rule).map_or_else(|| finding.message.clone(), |r| r.summary.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::tokens;

    #[test]
    fn tokens_are_estimated_on_the_safe_side() {
        assert_eq!(tokens(""), 0);
        assert_eq!(tokens("abc"), 1);
        assert_eq!(tokens("abcd"), 2);
    }
}
