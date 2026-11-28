//! What the tests of every SQL rule share. Each test uses only some of it.
#![allow(dead_code)]

use std::fmt::Write as _;

use tx0_config::{Effective, Level, ParamValue};
use tx0_diagnostics::suppress::Date;
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};
use tx0_sql::Dialect;
use tx0_sql_rules::{pack_with, rules};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/sql:{name}")).expect("rule exists")
}

/// Checks a rule on an annotated example in a dialect, and its variants. Lines that must
/// have a finding end with `-- want "text"`, which the shared checker reads in its form
/// `// want "text"`. The example must parse without errors.
pub(crate) fn example(name: &str, dialect: Dialect, text: &str) {
    let tree = tx0_sql::parse(text.as_bytes(), dialect);
    assert!(tree.errors().is_empty(), "the example is not valid {dialect:?}: {:?}", tree.errors());
    let text = text.replace("-- want \"", "-- // want \"");
    let rule = rule(name);
    let pack = pack_with(Some(dialect), Vec::new());
    check_example(&pack, rule.as_ref(), &text);
    check_variants(&pack, rule.as_ref(), &text, VARIANTS);
}

/// The messages of a rule's findings on a text in a dialect, with integer parameters set.
pub(crate) fn findings_with(name: &str, dialect: Dialect, params: &[(&str, i64)], text: &str) -> Vec<String> {
    let rule = rule(name);
    let mut effective = Effective {
        rule: rule.info().id.clone(),
        level: Level::Warning,
        params: rule.info().params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    for (key, value) in params {
        effective.params.insert((*key).to_owned(), ParamValue::Integer(*value));
    }
    let report = tx0_rule::check_file(
        &pack_with(Some(dialect), Vec::new()),
        &[(rule.as_ref(), &effective)],
        "a.sql",
        text,
        Date { year: 2026, month: 1, day: 1 },
    );
    report.findings.into_iter().map(|f| f.message).collect()
}

/// The fixed text and the applicability of each fix of a rule on a text.
pub(crate) fn fixed(
    name: &str,
    dialect: Dialect,
    text: &str,
) -> (String, Vec<tx0_diagnostics::Applicability>) {
    let rule = rule(name);
    let report = tx0_rule::testing::run(&pack_with(Some(dialect), Vec::new()), rule.as_ref(), text);
    let mut edits: Vec<tx0_diagnostics::Edit> = Vec::new();
    let mut kinds = Vec::new();
    for finding in &report.findings {
        if let Some(fix) = &finding.fix {
            kinds.push(fix.applicability);
            edits.extend(fix.edits.iter().cloned());
        }
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = text.to_owned();
    for edit in edits {
        out.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.replacement);
    }
    (out, kinds)
}

/// Changes that keep the meaning of SQL and must keep every finding and its identity.
/// Examples avoid strings and comments that span lines, which these changes would alter.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| format!("\n\n\n{t}")),
    ("spaces around operators", |t| {
        t.replace(" = ", "  =  ").replace(" <> ", "  <>  ").replace(" AND ", "  AND  ")
    }),
    ("comment lines", |t| {
        let mut out = String::new();
        for line in t.lines() {
            let indent = &line[..line.len() - line.trim_start().len()];
            if line.trim_start().starts_with("DELIMITER") || line.trim() == "GO" || line.trim() == "/" {
                let _ = writeln!(out, "{line}");
            } else {
                let _ = writeln!(out, "{indent}-- note\n{line}");
            }
        }
        out
    }),
    ("block comments", |t| {
        let mut out = String::new();
        for line in t.lines() {
            if line.trim_start().starts_with("DELIMITER")
                || line.trim() == "GO"
                || line.trim() == "/"
                || line.trim().is_empty()
            {
                let _ = writeln!(out, "{line}");
            } else {
                let _ = writeln!(out, "/* note */ {line}");
            }
        }
        out
    }),
    ("blank lines", |t| t.replace('\n', "\n\n")),
];
