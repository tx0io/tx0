//! What the tests of every JavaScript and TypeScript rule share.

use std::fmt::Write as _;

use tx0_config::ParamValue;
use tx0_rule::Rule;
use tx0_rule::testing::{Setup, Variant, check_example, check_example_as, check_variants, check_variants_as};
use tx0_ts::Dialect;
use tx0_ts_rules::{pack_with, rules};

/// Checks a rule on an annotated example and its variants in one dialect only, as `setup`
/// says and without the variants named in `skipped`. The example need not parse without
/// errors, for rules about forms the parser reports.
#[allow(dead_code)]
pub(crate) fn example_in(name: &str, dialect: Dialect, setup: &Setup<'_>, skipped: &[&str], text: &str) {
    let rule = rule(name);
    let pack = pack_with(dialect, Vec::new());
    check_example_as(&pack, rule.as_ref(), text, setup);
    let variants: Vec<Variant> = VARIANTS.iter().copied().filter(|(v, _)| !skipped.contains(v)).collect();
    check_variants_as(&pack, rule.as_ref(), text, &variants, setup);
}

/// [`example_in`] for TypeScript in a file at `path`, for rules that look at the name of
/// the file.
#[allow(dead_code)]
pub(crate) fn example_at(name: &str, path: &str, text: &str) {
    example_in(name, Dialect::TYPESCRIPT, &Setup { path, ..Setup::default() }, &[], text);
}

/// [`example_in`] for TypeScript with the limit `max` of a metric rule set low, so that a
/// small example goes over it.
#[allow(dead_code)]
pub(crate) fn example_max(name: &str, max: i64, text: &str) {
    let params = [("max", ParamValue::Integer(max))];
    example_in(
        name,
        Dialect::TYPESCRIPT,
        &Setup { path: "a.ts", params: &params, ..Setup::default() },
        &[],
        text,
    );
}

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

/// Checks a rule of the second phase on annotated example files, each read by the pack its
/// extension selects, and that the variants of every file keep the findings and their
/// identities.
#[allow(dead_code)]
pub(crate) fn project_example(name: &str, files: &[(&str, &str)]) {
    let packs = tx0_ts_rules::packs();
    for (path, text) in files {
        let pack = packs.iter().find(|p| p.handles(path)).expect("a pack for the file");
        assert!((pack.parse)(text.as_bytes()).errors().is_empty(), "{path} has syntax errors");
    }
    let rule = rule(name);
    tx0_rule::testing::check_project_example(&packs, rule.as_ref(), files);
    let identities = |files: &[(&str, &str)]| -> Vec<(String, String, String)> {
        let mut out: Vec<_> = tx0_rule::testing::run_project(&packs, rule.as_ref(), files)
            .into_iter()
            .flat_map(|(path, report)| {
                report.findings.into_iter().map(move |f| (path.clone(), f.message, f.identity.to_hex()))
            })
            .collect();
        out.sort();
        out
    };
    let original = identities(files);
    for (variant, change) in VARIANTS {
        let changed: Vec<(String, String)> =
            files.iter().map(|(p, t)| ((*p).to_owned(), change(t))).collect();
        let borrowed: Vec<(&str, &str)> = changed.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        assert_eq!(
            identities(&borrowed),
            original,
            "rule {name}: the variant `{variant}` changed the findings"
        );
    }
}
