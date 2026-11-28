//! What the tests of every XML rule share.

#![allow(dead_code)]

use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants, run};
use tx0_xml_rules::{pack_with, rules};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/xml:{name}")).expect("rule exists")
}

/// Turns expectations written as `<!-- want "text" -->` at the end of a line into the
/// `// want "text"` form of the test harness, inside a comment that the next line closes.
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

pub(crate) fn count(name: &str, text: &str) -> usize {
    run(&pack_with(Vec::new()), rule(name).as_ref(), text).findings.len()
}

/// Changes that keep the meaning of a document and must keep every finding and its
/// identity. The XML declaration must stay first, so nothing goes before the text.
const VARIANTS: &[Variant] = &[
    ("a comment after", |t| format!("{t}\n<!-- unrelated -->\n")),
    ("blank lines", |t| t.replace(">\n", ">\n\n")),
];
