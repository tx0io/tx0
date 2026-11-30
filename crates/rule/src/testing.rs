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

use tx0_config::{Effective, Level, ParamValue};
use tx0_diagnostics::LineIndex;
use tx0_diagnostics::suppress::Date;

use crate::{FileReport, LanguagePack, ProjectFile, Rule, Triggers, analyze_in, finish};

/// A change of source text that keeps its meaning, with a name for failure messages.
pub type Variant = (&'static str, fn(&str) -> String);

const TODAY: Date = Date { year: 2026, month: 1, day: 1 };

/// Where and how an example runs: the path of the file, the fact of the rule's
/// [`ProjectFile`](crate::ProjectFile), and parameters that replace the defaults.
#[derive(Clone, Copy, Debug)]
pub struct Setup<'a> {
    pub path: &'a str,
    pub project: Option<&'a str>,
    pub params: &'a [(&'a str, ParamValue)],
}

impl Default for Setup<'_> {
    fn default() -> Self {
        Self { path: "example", project: None, params: &[] }
    }
}

/// Runs one rule on `text` with its default parameters.
#[must_use]
pub fn run(pack: &LanguagePack, rule: &dyn Rule, text: &str) -> FileReport {
    run_as(pack, rule, text, &Setup::default())
}

/// Runs one rule on `text` with its default parameters and the given fact of its
/// [`ProjectFile`](crate::ProjectFile).
#[must_use]
pub fn run_in(pack: &LanguagePack, rule: &dyn Rule, text: &str, project: Option<&str>) -> FileReport {
    run_as(pack, rule, text, &Setup { project, ..Setup::default() })
}

/// Runs one rule on `text` as `setup` says.
///
/// # Panics
///
/// If the rule states triggers and finds something else without them, as the triggers may
/// only spare work.
#[must_use]
pub fn run_as(pack: &LanguagePack, rule: &dyn Rule, text: &str, setup: &Setup<'_>) -> FileReport {
    let info = rule.info();
    let mut params: BTreeMap<String, ParamValue> =
        info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect();
    for (name, value) in setup.params {
        params.insert((*name).to_owned(), value.clone());
    }
    let effective = Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params,
        because: Vec::new(),
    };
    let projects = [setup.project.map(str::to_owned)];
    let report =
        finish(analyze_in(pack, &[(rule, &effective)], setup.path, text, &projects), setup.path, TODAY);
    // Triggers may only spare work: without them the rule must find the same.
    if rule.triggers() != Triggers::ALWAYS {
        let always = Untriggered(rule);
        let untriggered = finish(
            analyze_in(pack, &[(&always, &effective)], setup.path, text, &projects),
            setup.path,
            TODAY,
        );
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
    check_example_as(pack, rule, text, &Setup::default());
}

/// Checks the findings of `rule` on an annotated example, with the given fact of its
/// [`ProjectFile`](crate::ProjectFile).
///
/// # Panics
///
/// With a list of every missing, unexpected or mismatched finding.
pub fn check_example_in(pack: &LanguagePack, rule: &dyn Rule, text: &str, project: Option<&str>) {
    check_example_as(pack, rule, text, &Setup { project, ..Setup::default() });
}

/// Checks the findings of `rule` on an annotated example that runs as `setup` says.
///
/// # Panics
///
/// With a list of every missing, unexpected or mismatched finding.
pub fn check_example_as(pack: &LanguagePack, rule: &dyn Rule, text: &str, setup: &Setup<'_>) {
    let lines = LineIndex::new(text);
    let mut wanted: BTreeMap<u32, String> = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if let Some((_, rest)) = line.rsplit_once("// want \"") {
            let expected = rest.strip_suffix('"').expect("a `// want` comment ends with a quote");
            wanted.insert(u32::try_from(number).unwrap_or(u32::MAX), expected.to_owned());
        }
    }
    let report = run_as(pack, rule, text, setup);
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
    check_variants_as(pack, rule, text, variants, &Setup::default());
}

/// [`check_variants`] for an example that runs as `setup` says.
///
/// # Panics
///
/// Naming the first variant that changes the outcome.
pub fn check_variants_as(
    pack: &LanguagePack,
    rule: &dyn Rule,
    text: &str,
    variants: &[Variant],
    setup: &Setup<'_>,
) {
    let identities = |text: &str| -> Vec<(String, tx0_fingerprint::Fingerprint)> {
        let mut out: Vec<_> =
            run_as(pack, rule, text, setup).findings.into_iter().map(|f| (f.message, f.identity)).collect();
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

/// Applies the fix of every finding of `rule` on `text` that has one and checks the round
/// trip: the fixed text parses with no more errors than the original, and the rule offers
/// no fix on it any more. Gives the fixed text and the applicability of each fix, in the
/// order of the findings.
///
/// # Panics
///
/// If no finding has a fix, if two fixes overlap, if the fixed text has more syntax errors
/// than the original, or if the rule still offers a fix on the fixed text.
#[must_use]
pub fn fixed(
    pack: &LanguagePack,
    rule: &dyn Rule,
    text: &str,
) -> (String, Vec<tx0_diagnostics::Applicability>) {
    fixed_as(pack, rule, text, &Setup::default())
}

/// [`fixed`] as `setup` says, for rules that depend on the path or the project file.
///
/// # Panics
///
/// As [`fixed`].
#[must_use]
pub fn fixed_as(
    pack: &LanguagePack,
    rule: &dyn Rule,
    text: &str,
    setup: &Setup<'_>,
) -> (String, Vec<tx0_diagnostics::Applicability>) {
    let report = run_as(pack, rule, text, setup);
    let mut edits = Vec::new();
    let mut applicabilities = Vec::new();
    for finding in &report.findings {
        let Some(fix) = finding.fix.as_ref() else { continue };
        applicabilities.push(fix.applicability);
        edits.extend(
            fix.edits.iter().map(|e| (e.span.start as usize, e.span.end as usize, e.replacement.as_str())),
        );
    }
    assert!(!applicabilities.is_empty(), "rule {}: no finding has a fix", rule.info().id);
    edits.sort_by_key(|(start, end, _)| (*start, *end));
    for pair in edits.windows(2) {
        assert!(pair[0].1 <= pair[1].0, "rule {}: two fixes overlap", rule.info().id);
    }
    let mut out = text.to_owned();
    for (start, end, replacement) in edits.iter().rev() {
        out.replace_range(*start..*end, replacement);
    }
    let errors = |text: &str| (pack.parse)(text.as_bytes()).errors().len();
    assert!(
        errors(&out) <= errors(text),
        "rule {}: the fixed text has more syntax errors than the original:\n{out}",
        rule.info().id
    );
    let again = run_as(pack, rule, &out, setup);
    assert!(
        again.findings.iter().all(|f| f.fix.is_none()),
        "rule {}: the rule still offers a fix after its fixes were applied:\n{out}",
        rule.info().id
    );
    (out, applicabilities)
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
        if let Some(summary) = crate::summarize(pack, path, text, true) {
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
