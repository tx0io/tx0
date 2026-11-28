//! What the tests of every CSS rule share.

#![allow(dead_code)]

use tx0_css::Dialect;
use tx0_css_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants, run};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/css:{name}")).expect("rule exists")
}

/// Turns expectations written as `/* want "text" */` at the end of a line into the
/// `// want "text"` form of the test harness, inside a comment that the next line closes,
/// so that plain CSS, which has no line comments, stays valid.
pub(crate) fn annotated(text: &str) -> String {
    let mut out = String::new();
    let mut close = false;
    for line in text.lines() {
        if close {
            out.push_str("*/");
            close = false;
        }
        if let Some((code, rest)) = line.rsplit_once("/* want \"")
            && let Some(expected) = rest.strip_suffix("\" */")
        {
            out.push_str(code);
            out.push_str("/* // want \"");
            out.push_str(expected);
            out.push('"');
            close = true;
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    if close {
        out.push_str("*/\n");
    }
    out
}

/// Checks a rule on an annotated plain CSS example and its variants.
pub(crate) fn example(name: &str, text: &str) {
    example_in(Dialect::CSS, name, text);
}

/// Checks a rule on an annotated example in a dialect, and its variants.
pub(crate) fn example_in(dialect: Dialect, name: &str, text: &str) {
    let text = annotated(text);
    let tree = tx0_css::parse(text.as_bytes(), dialect);
    assert!(tree.errors().is_empty(), "the example does not parse: {:?}\n{text}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(dialect, Vec::new());
    check_example(&pack, rule.as_ref(), &text);
    check_variants(&pack, rule.as_ref(), &text, VARIANTS);
}

/// The number of findings of a rule on a plain CSS text.
pub(crate) fn count(name: &str, text: &str) -> usize {
    count_in(Dialect::CSS, name, text)
}

pub(crate) fn count_in(dialect: Dialect, name: &str, text: &str) -> usize {
    run(&pack_with(dialect, Vec::new()), rule(name).as_ref(), text).findings.len()
}

/// Changes that keep the meaning of a stylesheet and must keep every finding and its
/// identity.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| format!("\n\n\n{t}")),
    ("a rule after", |t| format!("{t}\n.unrelated-rule {{ display: block; }}\n")),
    ("blank lines", |t| t.replace('\n', "\n\n")),
    ("indentation", |t| t.lines().flat_map(|l| ["  ", l, "\n"]).collect()),
];
