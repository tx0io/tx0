//! What the tests of every Python rule share.

use std::fmt::Write as _;

use tx0_config::ParamValue;
use tx0_python_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Setup, Variant, check_example_as, check_variants_as};

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/python:{name}")).expect("rule exists")
}

/// Checks a rule on an annotated example in a file `a.py`, and its variants. Lines that
/// must have a finding end with `# want "text"`, which the shared checker reads in its form
/// `// want "text"`.
#[allow(dead_code)]
pub(crate) fn example(name: &str, text: &str) {
    example_as(name, &Setup { path: "a.py", ..Setup::default() }, &[], text);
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
    example_as(name, &Setup { path: "a.py", params: &params, ..Setup::default() }, &[], text);
}

/// [`example`] as `setup` says, without the variants named in `skipped`.
#[allow(dead_code)]
pub(crate) fn example_as(name: &str, setup: &Setup<'_>, skipped: &[&str], text: &str) {
    let text = text.replace("# want \"", "# // want \"");
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example_as(&pack, rule.as_ref(), &text, setup);
    let variants: Vec<Variant> = VARIANTS.iter().copied().filter(|(v, _)| !skipped.contains(v)).collect();
    check_variants_as(&pack, rule.as_ref(), &text, &variants, setup);
}

/// Checks a rule of the second phase on annotated example files, which must be valid
/// Python, and that the variants of every file keep its findings and their identities.
#[allow(dead_code)]
pub(crate) fn project_example(name: &str, files: &[(&str, &str)]) {
    let files: Vec<(String, String)> =
        files.iter().map(|(p, t)| ((*p).to_owned(), t.replace("# want \"", "# // want \""))).collect();
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    for (path, text) in &files {
        let tree = tx0_python::parse(text.as_bytes());
        assert!(tree.errors().is_empty(), "{path} is not valid Python: {:?}", tree.errors());
    }
    let rule = rule(name);
    let packs = [pack_with(Vec::new())];
    tx0_rule::testing::check_project_example(&packs, rule.as_ref(), &files);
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
    let original = identities(&files);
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

/// Changes that keep the meaning of Python code and must keep every finding and its
/// identity. Examples avoid multi-line strings and backslash continuations, which these
/// changes would break.
const VARIANTS: &[Variant] = &[
    ("declarations before", |t| format!("unrelated = 1\n\n\n{t}")),
    ("spaces around operators", |t| {
        t.replace(" = ", "  =  ").replace(" == ", "  ==  ").replace(" is ", "  is  ").replace(" % ", "  %  ")
    }),
    ("comment lines", |t| {
        let mut out = String::new();
        for line in t.lines() {
            let indent = &line[..line.len() - line.trim_start().len()];
            let _ = writeln!(out, "{indent}# note\n{line}");
        }
        out
    }),
    ("blank lines", |t| t.replace('\n', "\n\n")),
];
