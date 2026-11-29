//! What the tests of every PHP rule share.
#![allow(dead_code)]

use std::fmt::Write as _;

use tx0_php_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/php:{name}")).expect("rule exists")
}

/// The text after the fixes of rule `name` on `text`, and their applicabilities. The shared
/// helper checks that the fixed text parses and that the rule offers no fix on it any more.
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<tx0_diagnostics::Applicability>) {
    let rule = rule(name);
    tx0_rule::testing::fixed(&pack_with(Vec::new()), rule.as_ref(), text)
}

/// Checks a rule on an annotated example, which must be valid PHP, and its variants.
pub(crate) fn example(name: &str, text: &str) {
    check(name, text, VARIANTS);
}

/// Checks a rule whose findings depend on comments: the variants that add comments are
/// left out.
pub(crate) fn example_where_comments_matter(name: &str, text: &str) {
    let variants: Vec<Variant> =
        VARIANTS.iter().copied().filter(|(name, _)| !name.contains("comment")).collect();
    check(name, text, &variants);
}

fn check(name: &str, text: &str, variants: &[Variant]) {
    let tree = tx0_php::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid PHP: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, variants);
}

/// Changes that keep the meaning of PHP code and must keep every finding and its
/// identity. Examples avoid heredocs, whose bodies these changes would alter.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| t.replacen("<?php\n", "<?php\n\n\n\n", 1)),
    ("a function after", |t| format!("{t}\nfunction unrelated_helper($u)\n{{\n    return $u + 1;\n}}\n")),
    ("spaces around operators", |t| {
        t.replace(" = ", "  =  ")
            .replace(" == ", "  ==  ")
            .replace(" && ", "  &&  ")
            .replace(" || ", "  ||  ")
    }),
    ("comment lines", |t| {
        let mut out = String::new();
        for (i, line) in t.lines().enumerate() {
            if i > 0 {
                let indent = &line[..line.len() - line.trim_start().len()];
                let _ = writeln!(out, "{indent}// note");
            }
            let _ = writeln!(out, "{line}");
        }
        out
    }),
    ("block comments", |t| t.replace("{\n", "{ /* note */\n")),
    ("blank lines", |t| t.replace('\n', "\n\n")),
];
