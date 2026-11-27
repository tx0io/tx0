//! What the tests of every Java rule share. Each test uses only some of it.
#![allow(dead_code)]

use std::fmt::Write as _;

use tx0_java_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/java:{name}")).expect("rule exists")
}

/// Checks a rule on an annotated example, which must be valid Java, and its variants.
pub(crate) fn example(name: &str, text: &str) {
    let tree = tx0_java::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Java: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, VARIANTS);
}

/// Checks a rule whose findings depend on comments, as a comment can say that code is
/// meant: the variants that add comments are left out.
pub(crate) fn example_where_comments_matter(name: &str, text: &str) {
    let tree = tx0_java::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Java: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    let variants: Vec<Variant> =
        VARIANTS.iter().copied().filter(|(name, _)| !name.contains("comment")).collect();
    check_variants(&pack, rule.as_ref(), text, &variants);
}

/// Changes that keep the meaning of Java code and must keep every finding and its
/// identity. Examples avoid text blocks, which these changes would alter.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| format!("\n\n\n{t}")),
    ("a class after", |t| format!("{t}\nclass Unrelated {{\n  int unrelated;\n}}\n")),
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
