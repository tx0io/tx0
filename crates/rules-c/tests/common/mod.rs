//! What the tests of every C rule share.

use std::fmt::Write as _;

use tx0_c_rules::{pack_with, rules};
use tx0_config::ParamValue;
use tx0_rule::Rule;
use tx0_rule::testing::{Setup, Variant, check_example, check_example_as, check_variants, check_variants_as};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/c:{name}")).expect("rule exists")
}

/// Checks a rule on an annotated example in a file `a.c`, which must be valid C, and its
/// variants.
#[allow(dead_code, reason = "not every test file has such a rule")]
pub(crate) fn example(name: &str, text: &str) {
    example_as(name, &Setup { path: "a.c", ..Setup::default() }, &[], text);
}

/// [`example`] for a file at `path`, for rules that look at the name of the file.
#[allow(dead_code)]
pub(crate) fn example_at(name: &str, path: &str, text: &str) {
    example_as(name, &Setup { path, ..Setup::default() }, &[], text);
}

/// [`example`] with the limit `max` of a metric rule set low, so that a small example
/// goes over it.
#[allow(dead_code)]
pub(crate) fn example_max(name: &str, max: i64, text: &str) {
    let params = [("max", ParamValue::Integer(max))];
    example_as(name, &Setup { path: "a.c", params: &params, ..Setup::default() }, &[], text);
}

/// [`example`] without the variants named in `skipped`, for a rule that the skipped
/// change is about, such as the unused function a variant adds.
#[allow(dead_code)]
pub(crate) fn example_except(name: &str, skipped: &[&str], text: &str) {
    example_as(name, &Setup { path: "a.c", ..Setup::default() }, skipped, text);
}

/// [`example`] as `setup` says, without the variants named in `skipped`.
#[allow(dead_code)]
pub(crate) fn example_as(name: &str, setup: &Setup<'_>, skipped: &[&str], text: &str) {
    let tree = tx0_c::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid C: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example_as(&pack, rule.as_ref(), text, setup);
    let variants: Vec<Variant> = VARIANTS.iter().copied().filter(|(v, _)| !skipped.contains(v)).collect();
    check_variants_as(&pack, rule.as_ref(), text, &variants, setup);
}

/// Checks a rule on an annotated example whose comments, blank lines or line layout are
/// what the rule looks at, with the variants that leave those alone.
#[allow(dead_code, reason = "not every test file has such a rule")]
pub(crate) fn example_plain(name: &str, text: &str) {
    let tree = tx0_c::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid C: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, &VARIANTS[..3]);
}

/// Changes that keep the meaning of C code and must keep every finding and its identity.
/// Examples avoid line continuations, which these changes would break.
const VARIANTS: &[Variant] = &[
    ("lines before", |t| format!("\n\n\n{t}")),
    ("a function after", |t| format!("{t}\nstatic inline int unrelated(int u)\n{{\n  return u + 1;\n}}\n")),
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

/// The findings of a rule, with its default parameters, on a file at a path.
#[allow(dead_code, reason = "not every test file has such a rule")]
pub(crate) fn findings_at(name: &str, path: &str, text: &str) -> Vec<tx0_diagnostics::Finding> {
    let rule = rule(name);
    let effective = tx0_config::Effective {
        rule: rule.info().id.clone(),
        level: tx0_config::Level::Warning,
        params: rule.info().params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let today = tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 };
    let pack = pack_with(Vec::new());
    tx0_rule::check_file(&pack, &[(rule.as_ref(), &effective)], path, text, today).findings
}
