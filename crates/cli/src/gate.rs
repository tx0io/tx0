//! `tx0 gate` and the `gate` tool: the conditions of `[gate]` on new code and on the whole
//! tree, evaluated on findings, metrics, duplication and coverage.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use tx0_diagnostics::{Finding, Severity};
use tx0_json::Value;
use tx0_quality::gate::{self, Counts, Inputs, NewCode, Outcome};

use crate::check::{Tree, checker};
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
    out.write_all(text.as_bytes()).map_err(|e| Error::Io(PathBuf::from("<output>"), e))?;
    if outcome.passed() {
        Ok(())
    } else {
        Err(Error::Gate(outcome.failed().iter().map(|c| c.summary()).collect()))
    }
}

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
    let measuring = Measuring::new(tree)?;
    let measured = measuring.measure(&[])?;
    let duplication = measuring.duplication(&measured)?;
    let gate = &tree.config.gate;
    let wants_coverage = gate.new.coverage.is_some() || gate.overall.coverage.is_some();
    let loaded = if wants_coverage { crate::coverage::load(tree, reports)? } else { None };

    let mut new_lines = BTreeMap::new();
    let mut tokens = BTreeMap::new();
    let mut new_findings = Counts::default();
    if let Some((revision, head)) = since {
        let options = Options {
            since: Some(if *head { report::Since::Head } else { report::Since::Revision(revision.clone()) }),
            max: Some(0),
            ..Options::default()
        };
        let outcome = report::select(tree, &checked, &options)?;
        new_findings = counts(&outcome.shown.iter().map(|&i| &checked.all[i]).collect::<Vec<_>>());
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
    });
    Ok(gate::evaluate(&Inputs {
        gate,
        findings: all,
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
    let outcome = evaluate(tree, since, &reports).map_err(|e| e.to_string().trim_end().to_owned())?;
    Ok((gate::agent(&outcome), gate::value(&outcome)))
}

pub(crate) const GATE_INPUT: &str = r#"{"type":"object","properties":{
"changed":{"type":"boolean","description":"new code is what changed and is not yet committed"},
"since":{"type":"string","description":"new code is what changed since this git revision, such as origin/main"},
"reports":{"type":"array","items":{"type":"string"},"description":"coverage reports, relative to the root; by default those in [coverage] of tx0.toml"}}}"#;
