//! What the tests of every Kotlin rule share. Each test uses only some of it.
#![allow(dead_code)]

use std::fmt::Write as _;

use tx0_diagnostics::Applicability;
use tx0_kotlin_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants, run};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/kotlin:{name}")).expect("rule exists")
}

/// Checks a rule on an annotated example, which must be valid Kotlin, and its variants.
pub(crate) fn example(name: &str, text: &str) {
    let tree = tx0_kotlin::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Kotlin: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, VARIANTS);
}

/// Checks a rule whose findings depend on comments, as a comment can say that code is
/// meant: the variants that add comments are left out.
pub(crate) fn example_where_comments_matter(name: &str, text: &str) {
    let tree = tx0_kotlin::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Kotlin: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    let variants: Vec<Variant> =
        VARIANTS.iter().copied().filter(|(name, _)| !name.contains("comment")).collect();
    check_variants(&pack, rule.as_ref(), text, &variants);
}

/// Checks a rule on an example where line numbers matter, such as a limit on lines: only
/// the variants that keep the lines.
pub(crate) fn example_where_lines_matter(name: &str, text: &str) {
    let tree = tx0_kotlin::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Kotlin: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    let variants: Vec<Variant> = VARIANTS
        .iter()
        .copied()
        .filter(|(name, _)| name.contains("spaces") || name.contains("block"))
        .collect();
    check_variants(&pack, rule.as_ref(), text, &variants);
}

/// The text after applying the fix of every finding of the rule `name`, and the
/// applicability of each fix.
///
/// # Panics
///
/// If a finding has no fix, or the fixed text does not parse.
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<Applicability>) {
    let rule = rule(name);
    let report = run(&pack_with(Vec::new()), rule.as_ref(), text);
    let mut out = text.to_owned();
    let mut applicabilities = Vec::new();
    for finding in report.findings.iter().rev() {
        let fix = finding.fix.as_ref().expect("every finding has a fix");
        applicabilities.push(fix.applicability);
        for edit in fix.edits.iter().rev() {
            out.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.replacement);
        }
    }
    applicabilities.reverse();
    assert!(tx0_kotlin::parse(out.as_bytes()).errors().is_empty(), "the fixed text does not parse:\n{out}");
    (out, applicabilities)
}

/// Changes that keep the meaning of Kotlin code and must keep every finding and its
/// identity. Examples avoid raw strings, which these changes would alter.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| format!("\n\n\n{t}")),
    ("a class after", |t| format!("{t}\nclass Unrelated {{\n    val unrelated = 1\n}}\n")),
    ("spaces around operators", |t| {
        t.replace(" = ", "  =  ")
            .replace(" == ", "  ==  ")
            .replace(" && ", "  &&  ")
            .replace(" || ", "  ||  ")
    }),
    ("comment lines", |t| {
        let mut out = String::new();
        for line in t.lines() {
            let indent = &line[..line.len() - line.trim_start().len()];
            let _ = writeln!(out, "{indent}// note\n{line}");
        }
        out
    }),
    ("block comments", |t| t.replace("{\n", "{ /* note */\n")),
    ("blank lines", |t| t.replace('\n', "\n\n")),
];
