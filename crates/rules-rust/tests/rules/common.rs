//! What the examples of every rule share. Each example uses only some of it.
#![allow(dead_code)]

use std::fmt::Write as _;

use tx0_rule::Rule;
use tx0_rule::testing::{Setup, Variant, check_example, check_example_as, check_variants, check_variants_as};
use tx0_rust_rules::{pack_with, rules};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/rust:{name}")).expect("rule exists")
}

/// Checks a rule on an annotated example, which must be valid Rust, and its variants.
pub(crate) fn example(name: &str, text: &str) {
    example_with(name, text, VARIANTS);
}

/// Checks a rule whose findings depend on comments, as a `// SAFETY:` comment: the variants
/// that add comments are left out.
pub(crate) fn example_where_comments_matter(name: &str, text: &str) {
    let variants: Vec<Variant> =
        VARIANTS.iter().copied().filter(|(name, _)| !name.contains("comment")).collect();
    example_with(name, text, &variants);
}

/// Checks a rule whose findings depend on the layout of lines: only the variants that keep
/// every line as it is.
pub(crate) fn example_where_lines_matter(name: &str, text: &str) {
    let variants: Vec<Variant> = VARIANTS
        .iter()
        .copied()
        .filter(|(name, _)| matches!(*name, "lines before" | "an item after"))
        .collect();
    example_with(name, text, &variants);
}

/// Checks a rule whose findings depend on the exact text, as the length of a file: no
/// variants.
pub(crate) fn example_exact(name: &str, text: &str) {
    example_with(name, text, &[]);
}

/// Checks a rule on an annotated example, with its variants, for a crate whose oldest Rust
/// is 1.`minor`, as the project fact of `Cargo.toml` gives it.
pub(crate) fn example_from(name: &str, minor: &str, text: &str) {
    let tree = tx0_rust::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Rust: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    let setup = Setup { path: "a.rs", project: Some(minor), ..Setup::default() };
    check_example_as(&pack, rule.as_ref(), text, &setup);
    check_variants_as(&pack, rule.as_ref(), text, VARIANTS, &setup);
}

fn example_with(name: &str, text: &str, variants: &[Variant]) {
    let tree = tx0_rust::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Rust: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, variants);
}

/// Changes that keep the meaning of Rust code and must keep every finding and its identity.
/// Examples avoid string literals that span lines, which these changes would alter.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| format!("\n\n\n{t}")),
    ("an item after", |t| format!("{t}\nfn unrelated() -> u8 {{\n    0\n}}\n")),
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

/// The text after applying the fix of every finding of the rule `name`, and the
/// applicability of each fix, with the round trip checked by `tx0_rule::testing::fixed`.
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<tx0_diagnostics::Applicability>) {
    tx0_rule::testing::fixed(&pack_with(Vec::new()), rule(name).as_ref(), text)
}
