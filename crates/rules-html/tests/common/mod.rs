//! What the tests of every HTML rule share.

#![allow(dead_code)]

use tx0_html_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants, run};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/html:{name}")).expect("rule exists")
}

/// Turns expectations written as `<!-- want "text" -->` at the end of a line into the
/// `// want "text"` form of the test harness, inside a comment that the next line closes,
/// so that the expectation is not text of the page.
pub(crate) fn annotated(text: &str) -> String {
    let mut out = String::new();
    let mut close = false;
    for line in text.lines() {
        if close {
            out.push_str("-->");
            close = false;
        }
        if let Some((code, rest)) = line.rsplit_once("<!-- want \"")
            && let Some(expected) = rest.strip_suffix("\" -->")
        {
            out.push_str(code);
            out.push_str("<!-- // want \"");
            out.push_str(expected);
            out.push('"');
            close = true;
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    if close {
        out.push_str("-->\n");
    }
    out
}

/// Checks a rule on an annotated example and its variants.
pub(crate) fn example(name: &str, text: &str) {
    let text = annotated(text);
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), &text);
    check_variants(&pack, rule.as_ref(), &text, VARIANTS);
}

/// The number of findings of a rule on a text.
pub(crate) fn count(name: &str, text: &str) -> usize {
    run(&pack_with(Vec::new()), rule(name).as_ref(), text).findings.len()
}

/// Changes that keep the meaning of a page and must keep every finding and its identity.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| format!("\n\n\n{t}")),
    ("a comment after", |t| format!("{t}\n<!-- unrelated -->\n")),
    ("blank lines", |t| t.replace('\n', "\n\n")),
    ("indentation", |t| t.lines().flat_map(|l| ["  ", l, "\n"]).collect()),
];
