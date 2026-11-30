//! `tx0 gate` and the `gate` tool: the conditions of `[gate]` on new code and on the whole
//! tree, evaluated on findings, metrics, duplication and coverage.

use std::collections::BTreeMap;
use std::io::Write;

use tx0_diagnostics::{Finding, Severity, SourceTexts};
use tx0_json::Value;
use tx0_quality::gate::{self, Counts, Inputs, Listed, NewCode, Outcome};

use crate::check::{Checked, Tree, checker};
use crate::coverage::{Since, take_since};
use crate::quality::Measuring;
use crate::report::{self, Options};
use crate::{Context, Error, Target, take_all, take_text};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Human,
    Agent,
    Json,
}

/// `tx0 gate`.
pub(crate) fn run(args: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut args = args.to_vec();
    let format = match take_text(&mut args, "--format")?.unwrap_or("human") {
        "human" => Format::Human,
        "agent" => Format::Agent,
        "json" => Format::Json,
        other => {
            return Err(Error::Usage(format!("unknown format `{other}`, expected human, agent or json")));
        }
    };
    let given = take_all(&mut args, "--coverage")?;
    let since = take_since(&mut args)?;
    let root = take_text(&mut args, "--root")?;
    let target = Target::find(&crate::paths(&args)?, root)?;
    let rules = checker();
    let tree = Tree::open(&target.root, &rules, context, &crate::check::Choice::default())?;
    let reports: Vec<String> = crate::coverage::reports(&tree, &given);
    let outcome = evaluate(&tree, since.as_ref(), &reports)?;
    let text = match format {
        Format::Human => gate::human(&outcome),
        Format::Agent => gate::agent(&outcome),
        Format::Json => gate::value(&outcome).to_json() + "\n",
    };
    out.write_all(text.as_bytes()).map_err(Error::output)?;
    if outcome.passed() {
        Ok(())
    } else {
        Err(Error::Gate(outcome.failed().iter().map(|c| c.summary()).collect()))
    }
}

/// Some of `findings` by level, one line each with the place, the rule, the message and the
/// id, as the gate lists them when a condition on findings fails.
fn listed(checked: &Checked, findings: &[usize], what: String) -> Listed {
    let mut listed = Listed { what, ..Listed::default() };
    let sources = checked.sources();
    let mut positions: Option<(&str, Option<tx0_diagnostics::Positions<'_>>)> = None;
    for &i in findings {
        let f = &checked.all[i];
        let list = match f.severity {
            Severity::Error => &mut listed.errors,
            Severity::Warning => &mut listed.warnings,
            Severity::Note => &mut listed.notes,
        };
        if list.len() >= gate::LISTED {
            continue;
        }
        if positions.as_ref().is_none_or(|(path, _)| *path != f.path) {
            positions = Some((&f.path, sources.positions(&f.path)));
        }
        let line =
            positions.as_ref().and_then(|(_, p)| p.as_ref()).map_or(0, |p| p.position(f.span.start).line + 1);
        let message: String =
            f.message.split(['\n', '\r']).next().unwrap_or("").chars().take(MESSAGE_CHARS).collect();
        list.push(format!(
            "{}:{line} {} {}: {message} ({})",
            f.path,
            f.severity.as_str(),
            f.rule,
            checked.ids[i]
        ));
    }
    listed
}

/// Characters of a message an offender shows.
const MESSAGE_CHARS: usize = 120;

fn counts(findings: &[&Finding]) -> Counts {
    let mut counts = Counts::default();
    for f in findings {
        match f.severity {
            Severity::Error => counts.errors += 1,
            Severity::Warning => counts.warnings += 1,
            Severity::Note => counts.notes += 1,
        }
    }
    counts
}

/// Checks and measures the tree and evaluates the gate.
fn evaluate(tree: &Tree<'_>, since: Option<&Since>, reports: &[String]) -> Result<Outcome, Error> {
    let checked = tree.check(&[])?;
    let all = counts(&checked.all.iter().collect::<Vec<_>>());
    let every: Vec<usize> = (0..checked.all.len()).collect();
    let all_listed =
        listed(&checked, &every, "every finding of the tree, at every level and certainty".to_owned());
    let measuring = Measuring::new(tree)?;
    let measured = measuring.measure(&[])?;
    let duplication = measuring.duplication(&measured)?;
    let gate = &tree.config.gate;
    let wants_coverage = gate.new.coverage.is_some() || gate.overall.coverage.is_some();
    let loaded = if wants_coverage { crate::coverage::load(tree, reports)? } else { None };

    let mut new_lines = BTreeMap::new();
    let mut tokens = BTreeMap::new();
    let mut new_findings = Counts::default();
    let mut new_listed = Listed::default();
    if let Some((revision, head)) = since {
        let options = Options {
            since: Some(if *head { report::Since::Head } else { report::Since::Revision(revision.clone()) }),
            max: Some(0),
            ..Options::default()
        };
        let outcome = report::select(tree, &checked, &options)?;
        new_findings = counts(&outcome.shown.iter().map(|&i| &checked.all[i]).collect::<Vec<_>>());
        let what = if *head {
            "findings that are new against the last commit, at every level and certainty".to_owned()
        } else {
            format!("findings that are new since {revision}, at every level and certainty")
        };
        new_listed = listed(&checked, &outcome.shown, what);
        let flag = if *head { "--changed".to_owned() } else { format!("--since {revision}") };
        new_lines = crate::newcode::new_lines(&tree.root, revision, *head)
            .map_err(|e| Error::Usage(format!("{flag}: {e}")))?;
        let project = measuring.project();
        for path in new_lines.keys() {
            let Some(file) = measured.file(path) else { continue };
            let stream =
                project.tokens(path, &file.content).map_err(|e| Error::Io(tree.root.join(path), e))?;
            if let Some(stream) = stream {
                tokens.insert(path.clone(), stream);
            }
        }
    }
    let new = since.map(|(revision, _)| NewCode {
        since: revision,
        lines: &new_lines,
        tokens: &tokens,
        findings: new_findings,
        listed: &new_listed,
    });
    Ok(gate::evaluate(&Inputs {
        gate,
        findings: all,
        listed: &all_listed,
        measured: &measured,
        duplication: &duplication,
        coverage: loaded.as_ref().map(|l| &l.mapped),
        new,
    }))
}

/// The `gate` tool: the report in the agent format and as JSON.
pub(crate) fn tool(
    tree: &Tree<'_>,
    since: Option<&Since>,
    reports: &[String],
) -> Result<(String, Value), String> {
    let reports = if reports.is_empty() { tree.config.coverage.reports.clone() } else { reports.to_vec() };
    let mut outcome = evaluate(tree, since, &reports).map_err(|e| e.to_string().trim_end().to_owned())?;
    // Agents compare the counts with those of `check_changed`, which counts something else.
    let counted =
        outcome.conditions.iter().any(|c| matches!(c.name, "errors" | "warnings" | "notes" | "findings"));
    if counted {
        outcome.notes.push(match since {
            None => "conditions on findings count the whole tree; check_changed counts only what changed in its session".to_owned(),
            Some((_, true)) => "check_changed counts from the start of its session, not from the last commit, and counts a finding reported twice at the same place once; check_changed with since: HEAD counts against the last commit as this does".to_owned(),
            Some((revision, false)) => format!("check_changed with since: {revision} counts against the same revision, and counts a finding reported twice at the same place once"),
        });
    }
    Ok((gate::agent(&outcome), gate::value(&outcome)))
}

pub(crate) const GATE_INPUT: &str = r#"{"type":"object","properties":{
"changed":{"type":"boolean","description":"new code is what changed and is not yet committed"},
"since":{"type":"string","description":"new code is what changed since this git revision, such as origin/main"},
"reports":{"type":"array","items":{"type":"string"},"description":"coverage reports, relative to the root; by default those in [coverage] of tx0.toml"}}}"#;
