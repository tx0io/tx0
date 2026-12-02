//! What the tests of a rule check, and what the rule does on its own examples: fixes that
//! leave code which parses and which the rule no longer reports, rules for a framework that
//! stay silent without its import, and no two rules that report the same places with the
//! same message.

use std::collections::{BTreeMap, BTreeSet};

use tx0_config::{Effective, Level};
use tx0_diagnostics::Finding;
use tx0_rule::{LanguagePack, Rule, analyze};

use super::{Audited, Problem, Spec};

/// Libraries and frameworks whose names in an id or a summary make a rule a rule for that
/// framework, which must find nothing in a file that does not import it.
const FRAMEWORKS: &[&str] = &[
    "django",
    "flask",
    "fastapi",
    "pytest",
    "numpy",
    "pandas",
    "sqlalchemy",
    "react",
    "angular",
    "vue",
    "express",
    "jquery",
    "lodash",
    "spring",
    "junit",
    "mockito",
    "hibernate",
    "gin",
    "gorm",
    "unittest",
];

/// Rules that an annotated example of one file cannot show, with the reason: the comment
/// would change what is found, or the rule needs more than one file. Their tests check
/// the finding another way, and must still exist.
pub(crate) const UNANNOTATED: &[(&str, &str)] = &[
    ("tx0/c:line-comment-continued", "the finding is a comment that ends in a backslash"),
    (
        "tx0/c:macro-repeats-side-effect",
        "the rule needs the view of the translation unit, which its test builds",
    ),
    (
        "tx0/go:undocumented-blank-import",
        "a comment after the import is the documentation the rule looks for",
    ),
    ("tx0/python:whitespace-at-line-end", "the finding is a line that ends in spaces"),
    ("tx0/python:missing-final-newline", "the finding is the end of a file without a line break"),
    ("tx0/ts:line-continuation-string", "the finding is a string line that ends in a backslash"),
];

/// Rules for a framework that are right to report without an import, with the reason.
pub(crate) const UNGATED: &[(&str, &str)] = &[
    (
        "tx0/python:django-debug-setting",
        "a settings module imports nothing from Django; the rule reads only files named as settings",
    ),
    (
        "tx0/ts:react-raw-html",
        "the prop is React's own name, and with the automatic JSX runtime a file imports nothing from React",
    ),
];

pub(crate) fn check(rules: &[Audited<'_>]) -> Vec<Problem> {
    let mut out = Vec::new();
    for rule in rules {
        out.extend(tests(rule));
        if rule.rule.project().is_none() {
            out.extend(behaviour(rule));
        }
    }
    out.extend(duplicates(rules));
    out
}

fn effective(rule: &dyn Rule) -> Effective {
    let info = rule.info();
    Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

fn findings(pack: &LanguagePack, rule: &dyn Rule, text: &str) -> Vec<Finding> {
    let effective = effective(rule);
    analyze(pack, &[(rule, &effective)], "example", text).findings
}

/// Whether a line of an example is code the rule must leave alone: a line without a
/// finding that is more than an import, the head of a declaration or punctuation. Comments
/// and imports count only for rules about them.
fn quiet_code(spec: &Spec, line: &str, structure: bool) -> bool {
    let trimmed = line.trim();
    let markers: &[&str] = if spec.key == "python" { &["#"] } else { &["//", "/*", "*"] };
    let comment = markers.iter().any(|c| trimmed.starts_with(c));
    let head = trimmed.ends_with('{') || trimmed.ends_with(':') || trimmed.starts_with("package ");
    !line.contains(spec.want)
        && !line.contains("// want \"")
        && trimmed.chars().any(char::is_alphanumeric)
        && (structure || !(spec.import)(line))
        && !head
        && (structure || !comment)
}

/// What the tests of the rule check: an example with a finding and code without one that
/// also runs the variants, and a test of every fix that names its applicability.
fn tests(rule: &Audited<'_>) -> Vec<Problem> {
    let mut out = Vec::new();
    if rule.spec.is_table_row() {
        return out;
    }
    let mut add = |message: String| out.push(Problem::new(rule.id(), "tests", message));
    let examples: Vec<_> = rule.variant_examples().collect();
    if UNANNOTATED.iter().any(|(id, _)| *id == rule.id()) {
        if !rule.mentioned_in_tests {
            add("no test checks the rule".into());
        }
    } else if examples.is_empty() {
        add("no example of the rule runs through the variants".into());
    } else {
        let texts: Vec<&str> =
            examples.iter().flat_map(|c| c.files.iter().map(|(_, t)| t.as_str())).collect();
        let computed = examples.iter().any(|c| c.files.is_empty());
        let positive = texts.iter().any(|t| t.contains(rule.spec.want));
        let comments = [
            "comment",
            "todo",
            "task",
            "directive",
            "license",
            "constraint",
            "doc",
            "import",
            "include",
            "header",
        ]
        .iter()
        .any(|w| rule.name.contains(w));
        let negative = texts.iter().any(|t| t.lines().any(|l| quiet_code(rule.spec, l, comments)));
        if !positive && !computed {
            add("no example has a line that the rule must report".into());
        }
        if !negative && !computed {
            add("no example has code that the rule must leave alone".into());
        }
    }
    let declared = rule.definition.as_ref().map(|d| (d.fixes, d.applicabilities.clone()));
    if let Some((true, applicabilities)) = declared {
        if rule.fix_tests.is_empty() {
            add("the rule offers a fix, and no test applies it".into());
        } else {
            // A safe fix of a rule outside tier `default` is offered as unsafe.
            let as_offered = |a: &'static str| {
                if a == "Safe" && rule.rule.info().tier != tx0_config::Tier::Default { "Unsafe" } else { a }
            };
            let mut offered: Vec<&str> = applicabilities.into_iter().map(as_offered).collect();
            offered.dedup();
            for applicability in offered {
                if !rule.fix_tests.iter().any(|named| named.contains(&applicability)) {
                    add(format!("the rule offers {applicability} fixes, and no fix test expects one"));
                }
            }
        }
    }
    out
}

/// The text after applying the fixes of `findings`, leaving out a fix whose edits overlap
/// one applied before, and how many were left out.
pub(crate) fn apply_fixes(text: &str, findings: &[Finding]) -> (String, usize) {
    let mut taken: Vec<(u32, u32, String)> = Vec::new();
    let mut skipped = 0;
    for fix in findings.iter().filter_map(|f| f.fix.as_ref()) {
        let overlaps = fix.edits.iter().any(|e| {
            taken
                .iter()
                .any(|(start, end, _)| e.span.start < *end && *start < e.span.end || e.span.start == *start)
        });
        if overlaps {
            skipped += 1;
            continue;
        }
        taken.extend(fix.edits.iter().map(|e| (e.span.start, e.span.end, e.replacement.clone())));
    }
    taken.sort_by_key(|(start, end, _)| (*start, *end));
    let mut out = text.to_owned();
    for (start, end, replacement) in taken.iter().rev() {
        out.replace_range(*start as usize..*end as usize, replacement);
    }
    (out, skipped)
}

fn framework(rule: &Audited<'_>) -> Option<&'static str> {
    let info = rule.rule.info();
    let text = format!("{} {}", rule.name.replace('-', " "), info.summary).to_lowercase();
    let words: BTreeSet<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
    FRAMEWORKS.iter().copied().find(|f| words.contains(f))
}

/// What the rule does on its examples: its fixes round trip, and a rule for a framework
/// is silent once the imports are gone.
fn behaviour(rule: &Audited<'_>) -> Vec<Problem> {
    let mut out = Vec::new();
    let spec = rule.spec;
    let framework = framework(rule).filter(|_| !UNGATED.iter().any(|(id, _)| *id == rule.id()));
    for call in &rule.examples {
        let [(_, text)] = call.files.as_slice() else { continue };
        let pack = (spec.pack)(&call.helper);
        let text = (spec.prepare)(text);
        let found = findings(&pack, rule.rule.as_ref(), &text);
        if found.iter().any(|f| f.fix.is_some()) {
            out.extend(round_trip(rule, &pack, &text, found.clone()));
        }
        if let Some(framework) = framework
            && !found.is_empty()
        {
            let stripped: String =
                text.lines().filter(|l| !(spec.import)(l)).flat_map(|l| [l, "\n"]).collect();
            if !findings(&pack, rule.rule.as_ref(), &stripped).is_empty() {
                out.push(Problem::new(
                    rule.id(),
                    "organization",
                    format!("a rule for {framework} reports in a file that imports nothing ({})", call.file),
                ));
            }
        }
    }
    out
}

/// Applies the fixes of the rule to an example until none is left: the outcome must parse
/// as well as the example did, and the rule must not report again what it fixed.
fn round_trip(rule: &Audited<'_>, pack: &LanguagePack, text: &str, mut found: Vec<Finding>) -> Vec<Problem> {
    let mut out = Vec::new();
    let errors = (pack.parse)(text.as_bytes()).errors().len();
    let mut current = text.to_owned();
    for _ in 0..4 {
        let (fixed, skipped) = apply_fixes(&current, &found);
        let now = (pack.parse)(fixed.as_bytes()).errors().len();
        if now > errors {
            out.push(Problem::new(
                rule.id(),
                "examples",
                format!("its fixes leave code that does not parse:\n{fixed}"),
            ));
            return out;
        }
        found = findings(pack, rule.rule.as_ref(), &fixed);
        if !found.iter().any(|f| f.fix.is_some()) {
            return out;
        }
        if skipped == 0 {
            out.push(Problem::new(
                rule.id(),
                "examples",
                format!("it still reports with a fix after its fixes were applied:\n{fixed}"),
            ));
            return out;
        }
        current = fixed;
    }
    out
}

/// The findings of a rule on the examples of its pack: example, start, end, message.
type Places = BTreeSet<(usize, u32, u32, String)>;

/// Rules of one pack that report exactly the same places with the same messages on every
/// example of the pack.
fn duplicates(rules: &[Audited<'_>]) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut by_pack: BTreeMap<&str, Vec<&Audited<'_>>> = BTreeMap::new();
    for rule in rules.iter().filter(|r| r.rule.project().is_none()) {
        by_pack.entry(rule.spec.key).or_default().push(rule);
    }
    for members in by_pack.values() {
        let spec: &Spec = members[0].spec;
        let mut seen: BTreeMap<usize, Places> = BTreeMap::new();
        let examples: Vec<(&str, String)> = members
            .iter()
            .flat_map(|r| r.examples.iter())
            .filter_map(|c| match c.files.as_slice() {
                [(_, text)] => Some((c.helper.as_str(), (spec.prepare)(text))),
                _ => None,
            })
            .collect();
        let effective: Vec<Effective> = members.iter().map(|r| effective(r.rule.as_ref())).collect();
        let mut by_helper: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, (helper, _)) in examples.iter().enumerate() {
            by_helper.entry(helper).or_default().push(i);
        }
        for (helper, indexes) in by_helper {
            let pack = (spec.pack)(helper);
            let list: Vec<(&dyn Rule, &Effective)> =
                members.iter().map(|r| r.rule.as_ref()).zip(effective.iter()).collect();
            for i in indexes {
                for finding in analyze(&pack, &list, "example", &examples[i].1).findings {
                    let Some(rule) = members.iter().position(|r| r.id() == finding.rule) else { continue };
                    seen.entry(rule).or_default().insert((
                        i,
                        finding.span.start,
                        finding.span.end,
                        finding.message,
                    ));
                }
            }
        }
        let mut groups: BTreeMap<&Places, Vec<usize>> = BTreeMap::new();
        for (rule, places) in &seen {
            groups.entry(places).or_default().push(*rule);
        }
        for group in groups.values().filter(|g| g.len() > 1) {
            for other in &group[1..] {
                out.push(Problem::new(
                    members[*other].id(),
                    "organization",
                    format!(
                        "it reports the same places with the same messages as `{}`",
                        members[group[0]].id()
                    ),
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use tx0_diagnostics::{Applicability, Edit, Finding, Fix, Severity, Span};

    use super::{apply_fixes, quiet_code};

    fn finding(edits: &[(u32, u32, &str)]) -> Finding {
        Finding {
            rule: "tx0/go:x".into(),
            severity: Severity::Warning,
            path: "example".into(),
            span: Span::new(0, 0),
            message: String::new(),
            labels: Vec::new(),
            notes: Vec::new(),
            fix: Some(Fix {
                description: String::new(),
                applicability: Applicability::Safe,
                edits: edits
                    .iter()
                    .map(|(s, e, r)| Edit { span: Span::new(*s, *e), replacement: (*r).into() })
                    .collect(),
            }),
            identity: tx0_diagnostics::identity("tx0/go:x", "", "", 0),
        }
    }

    #[test]
    fn fixes_are_applied_without_overlaps() {
        let (out, skipped) =
            apply_fixes("abcdef", &[finding(&[(0, 1, "A"), (4, 5, "E")]), finding(&[(2, 3, "C")])]);
        assert_eq!((out.as_str(), skipped), ("AbCdEf", 0));
        let (out, skipped) = apply_fixes("abcdef", &[finding(&[(0, 3, "x")]), finding(&[(2, 4, "y")])]);
        assert_eq!((out.as_str(), skipped), ("xdef", 1));
    }

    #[test]
    fn quiet_code_is_a_line_of_code_without_a_finding() {
        let specs = crate::audit::specs();
        let (go, python) = (&specs[0], &specs[1]);
        assert!(quiet_code(go, "\tx = y", false));
        assert!(quiet_code(go, "var x = y", false));
        assert!(!quiet_code(go, "\tx = x // want \"itself\"", false));
        assert!(!quiet_code(go, "    // note", false));
        assert!(quiet_code(go, "    // TODO later", true), "comments count for rules about them");
        assert!(!quiet_code(go, "  }", false));
        assert!(!quiet_code(go, "func f() {", false));
        assert!(quiet_code(go, "func g() {}", false));
        assert!(!quiet_code(go, "import \"fmt\"", false));
        assert!(!quiet_code(python, "    x = x  # want \"itself\"", false));
        assert!(!quiet_code(python, "from a import b", false));
        assert!(!quiet_code(python, "def f(x):", false));
    }
}
