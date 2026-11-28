//! What the tests of every C rule share.

use std::fmt::Write as _;

use tx0_cpp_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/cpp:{name}")).expect("rule exists")
}

/// The lines, counted from 1, and messages of the findings of a rule on a file with the
/// given path, for rules that depend on the kind of file.
pub(crate) fn findings_at(name: &str, path: &str, text: &str) -> Vec<(usize, String)> {
    let rule = rule(name);
    let info = rule.info();
    let effective = tx0_config::Effective {
        rule: info.id.clone(),
        level: info.level,
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let today = tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 };
    let report =
        tx0_rule::check_file(&pack_with(Vec::new()), &[(rule.as_ref(), &effective)], path, text, today);
    report
        .findings
        .iter()
        .map(|f| (text[..f.span.start as usize].matches('\n').count() + 1, f.message.clone()))
        .collect()
}

/// Checks a rule on an annotated example, which must be valid C++, and its variants.
pub(crate) fn example(name: &str, text: &str) {
    let tree = tx0_cpp::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid C++: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, VARIANTS);
}

/// Changes that keep the meaning of C code and must keep every finding and its identity.
/// Examples avoid line continuations, which these changes would break.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| format!("\n\n\n{t}")),
    ("a function after", |t| format!("{t}\nstatic int unrelated(int u)\n{{\n  return u + 1;\n}}\n")),
    ("a declaration before", |t| format!("struct unrelated {{ int u; }};\n{t}")),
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
            let _ = writeln!(out, "{indent}/* note */\n{line}");
        }
        out
    }),
    ("block comments", |t| t.replace("{\n", "{ /* note */\n")),
    ("blank lines", |t| t.replace('\n', "\n\n")),
];
