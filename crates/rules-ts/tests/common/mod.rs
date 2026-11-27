//! What the tests of every JavaScript and TypeScript rule share.

use std::fmt::Write as _;

use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};
use tx0_ts::Dialect;
use tx0_ts_rules::{pack_with, rules};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/ts:{name}")).expect("rule exists")
}

/// Checks a rule on an annotated example and its variants, in every dialect that reads the
/// example without errors. TypeScript must be one of them.
#[allow(dead_code)]
pub(crate) fn example(name: &str, text: &str) {
    let rule = rule(name);
    let mut dialects = 0;
    for dialect in [Dialect::TYPESCRIPT, Dialect::JAVASCRIPT, Dialect::TSX] {
        if !tx0_ts::parse(text.as_bytes(), dialect).errors().is_empty() {
            assert!(dialect != Dialect::TYPESCRIPT, "the example is not valid TypeScript");
            continue;
        }
        let pack = pack_with(dialect, Vec::new());
        check_example(&pack, rule.as_ref(), text);
        check_variants(&pack, rule.as_ref(), text, VARIANTS);
        dialects += 1;
    }
    assert!(dialects > 0);
}

/// Checks a rule on an annotated example with JSX and its variants, in TypeScript with JSX
/// and, if it reads the example without errors, in JavaScript.
#[allow(dead_code)]
pub(crate) fn example_tsx(name: &str, text: &str) {
    let rule = rule(name);
    let mut dialects = 0;
    for dialect in [Dialect::TSX, Dialect::JAVASCRIPT] {
        if !tx0_ts::parse(text.as_bytes(), dialect).errors().is_empty() {
            assert!(dialect != Dialect::TSX, "the example is not valid TypeScript with JSX");
            continue;
        }
        let pack = pack_with(dialect, Vec::new());
        check_example(&pack, rule.as_ref(), text);
        check_variants(&pack, rule.as_ref(), text, VARIANTS);
        dialects += 1;
    }
    assert!(dialects > 0);
}

/// Changes that keep the meaning of JavaScript and TypeScript code and must keep every
/// finding and its identity. Lines are only added where a line break is already allowed,
/// so automatic semicolon insertion reads the code as before; examples avoid template
/// literals that span lines, which these changes would alter.
const VARIANTS: &[Variant] = &[
    ("declarations before", |t| format!("const unrelated = 1;\n\n\n{t}")),
    ("spaces around operators", |t| {
        t.replace(" = ", "  =  ")
            .replace(" === ", "  ===  ")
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
