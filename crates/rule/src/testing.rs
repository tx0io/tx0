//! Testing rules: annotated examples and variants that must not change the outcome.
//!
//! An example is source code with expectations in comments. A line that ends with
//! `// want "text"` must have exactly one finding of the rule on it whose message contains
//! `text`; every other line must have none.
//!
//! ```text
//! x = x // want "assigned to itself"
//! ```
//!
//! [`check_variants`] runs the same example after changes that do not change what the code
//! means, and requires the same findings with the same identities.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tx0_config::{Effective, Level};
use tx0_diagnostics::LineIndex;
use tx0_diagnostics::suppress::Date;

use crate::{FileReport, LanguagePack, ProjectFile, Rule, Triggers, analyze_in, finish};

/// A change of source text that keeps its meaning, with a name for failure messages.
pub type Variant = (&'static str, fn(&str) -> String);

const TODAY: Date = Date { year: 2026, month: 1, day: 1 };

/// Runs one rule on `text` with its default parameters.
#[must_use]
pub fn run(pack: &LanguagePack, rule: &dyn Rule, text: &str) -> FileReport {
    run_in(pack, rule, text, None)
}

/// Runs one rule on `text` with its default parameters and the given fact of its
/// [`ProjectFile`](crate::ProjectFile).
///
/// # Panics
///
/// If the rule states triggers and finds something else without them, as the triggers may
/// only spare work.
#[must_use]
pub fn run_in(pack: &LanguagePack, rule: &dyn Rule, text: &str, project: Option<&str>) -> FileReport {
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let projects = [project.map(str::to_owned)];
    let report =
        finish(analyze_in(pack, &[(rule, &effective)], "example", text, &projects), "example", TODAY);
    // Triggers may only spare work: without them the rule must find the same.
    if rule.triggers() != Triggers::ALWAYS {
        let always = Untriggered(rule);
        let untriggered =
            finish(analyze_in(pack, &[(&always, &effective)], "example", text, &projects), "example", TODAY);
        assert_eq!(
            report, untriggered,
            "the triggers of {} keep it from findings it makes without them on this example:\n{text}",
            info.id
        );
    }
    report
}

/// A rule as it is, but run on every file whatever its triggers say.
struct Untriggered<'r>(&'r dyn Rule);

impl Rule for Untriggered<'_> {
    fn info(&self) -> &tx0_config::RuleInfo {
        self.0.info()
    }

    fn check(&self, cx: &mut crate::Context<'_>) {
        self.0.check(cx);
    }

    fn project(&self) -> Option<&dyn tx0_project::ProjectRule> {
        self.0.project()
    }

    fn project_file(&self) -> Option<ProjectFile> {
        self.0.project_file()
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        self.0.as_any()
    }
}

/// Checks the findings of `rule` on an annotated example.
///
/// # Panics
///
/// With a list of every missing, unexpected or mismatched finding.
pub fn check_example(pack: &LanguagePack, rule: &dyn Rule, text: &str) {
    check_example_in(pack, rule, text, None);
}

/// Checks the findings of `rule` on an annotated example, with the given fact of its
/// [`ProjectFile`](crate::ProjectFile).
///
/// # Panics
///
/// With a list of every missing, unexpected or mismatched finding.
pub fn check_example_in(pack: &LanguagePack, rule: &dyn Rule, text: &str, project: Option<&str>) {
    let lines = LineIndex::new(text);
    let mut wanted: BTreeMap<u32, String> = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if let Some((_, rest)) = line.rsplit_once("// want \"") {
            let expected = rest.strip_suffix('"').expect("a `// want` comment ends with a quote");
            wanted.insert(u32::try_from(number).unwrap_or(u32::MAX), expected.to_owned());
        }
    }
    let report = run_in(pack, rule, text, project);
    let mut found: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for finding in &report.findings {
        found.entry(lines.position(text, finding.span.start).line).or_default().push(finding.message.clone());
    }
    let mut problems = String::new();
    for (line, expected) in &wanted {
        match found.get(line).map(Vec::as_slice) {
            Some([message]) if message.contains(expected.as_str()) => {}
            Some(messages) => {
                let _ = writeln!(
                    problems,
                    "line {}: expected one finding with {expected:?}, got {messages:?}",
                    line + 1
                );
            }
            None => {
                let _ =
                    writeln!(problems, "line {}: expected a finding with {expected:?}, got none", line + 1);
            }
        }
    }
    for (line, messages) in &found {
        if !wanted.contains_key(line) {
            let _ = writeln!(problems, "line {}: unexpected {messages:?}", line + 1);
        }
    }
    assert!(problems.is_empty(), "rule {} on its example:\n{problems}", rule.info().id);
}

/// Checks that `rule` reports the same findings, with the same identities, after each
/// change in `variants` is applied to `text`. Each variant is a function from the original
/// text to one with the same meaning.
///
/// # Panics
///
/// Naming the first variant that changes the outcome.
pub fn check_variants(pack: &LanguagePack, rule: &dyn Rule, text: &str, variants: &[Variant]) {
    let identities = |text: &str| -> Vec<(String, tx0_fingerprint::Fingerprint)> {
        let mut out: Vec<_> =
            run(pack, rule, text).findings.into_iter().map(|f| (f.message, f.identity)).collect();
        out.sort();
        out
    };
    let original = identities(text);
    for (name, change) in variants {
        let changed = change(text);
        assert_eq!(
            identities(&changed),
            original,
            "rule {}: the variant `{name}` changed the findings",
            rule.info().id
        );
    }
}

/// Runs a rule of the second phase on a project of several files, each checked by the pack
/// that handles its path, and gives the findings of each file.
///
/// # Panics
///
/// If the rule is not a rule of the second phase, or no pack handles a path.
#[must_use]
pub fn run_project(
    packs: &[LanguagePack],
    rule: &dyn Rule,
    files: &[(&str, &str)],
) -> Vec<(String, FileReport)> {
    let project_rule = rule.project().expect("a rule of the second phase");
    let info = rule.info();
    let params: BTreeMap<String, tx0_config::ParamValue> =
        info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect();
    let mut summaries = Vec::new();
    for (path, text) in files {
        let pack = packs.iter().find(|p| p.handles(path)).expect("a pack for every example file");
        if let Some(summary) = crate::summarize(pack, path, text) {
            summaries.push(tx0_project::ProjectFile {
                path: (*path).into(),
                summary: std::sync::Arc::new(summary),
            });
        }
    }
    let Some(family) = summaries.first().map(|f| f.summary.family) else { return Vec::new() };
    let project = tx0_project::Project::new(family, summaries);
    let level = if info.level == Level::Off { Level::Warning } else { info.level };
    let severity = match level {
        Level::Note => tx0_diagnostics::Severity::Note,
        Level::Error => tx0_diagnostics::Severity::Error,
        _ => tx0_diagnostics::Severity::Warning,
    };
    let mut out = Vec::new();
    for (path, text) in files {
        let Some(file) = project.file_of(path) else { continue };
        let outcome = tx0_project::check_file(&project, file, &[(project_rule, info, &params)]);
        let rendered = tx0_project::render(project.summary(file), path, &outcome, |_| Some(severity));
        let pack = packs.iter().find(|p| p.handles(path)).expect("a pack for every example file");
        let mut analysis = crate::analyze(pack, &[], path, text);
        for (finding, line) in rendered {
            analysis.findings.push(finding);
            analysis.lines.push(line);
        }
        out.push(((*path).to_owned(), crate::finish(analysis, path, TODAY)));
    }
    out
}

/// Checks the findings of a rule of the second phase on annotated example files, as
/// [`check_example`] does for one file: every line ending in `// want "text"` in any file
/// must have one finding whose message contains `text`, and no other line any.
///
/// # Panics
///
/// With a list of every missing, unexpected or mismatched finding.
pub fn check_project_example(packs: &[LanguagePack], rule: &dyn Rule, files: &[(&str, &str)]) {
    let reports = run_project(packs, rule, files);
    let mut problems = String::new();
    for (path, text) in files {
        let lines = LineIndex::new(text);
        let mut wanted: BTreeMap<u32, String> = BTreeMap::new();
        for (number, line) in text.lines().enumerate() {
            if let Some((_, rest)) = line.rsplit_once("// want \"") {
                let expected = rest.strip_suffix('"').expect("a `// want` comment ends with a quote");
                wanted.insert(u32::try_from(number).unwrap_or(u32::MAX), expected.to_owned());
            }
        }
        let mut found: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        if let Some((_, report)) = reports.iter().find(|(p, _)| p == path) {
            for finding in &report.findings {
                found
                    .entry(lines.position(text, finding.span.start).line)
                    .or_default()
                    .push(finding.message.clone());
            }
        }
        for (line, expected) in &wanted {
            match found.get(line).map(Vec::as_slice) {
                Some([message]) if message.contains(expected.as_str()) => {}
                other => {
                    let _ = writeln!(
                        problems,
                        "{path}:{}: expected one finding with {expected:?}, got {other:?}",
                        line + 1
                    );
                }
            }
        }
        for (line, messages) in &found {
            if !wanted.contains_key(line) {
                let _ = writeln!(problems, "{path}:{}: unexpected {messages:?}", line + 1);
            }
        }
    }
    assert!(problems.is_empty(), "rule {} on its example:\n{problems}", rule.info().id);
}
