//! What the tests of every Go rule share.

use tx0_config::ParamValue;
use tx0_go_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Setup, Variant, check_example_as, check_variants_as};

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists")
}

/// Checks a rule on an annotated example in a file `a.go`, and its variants.
#[allow(dead_code)]
pub(crate) fn example(name: &str, text: &str) {
    example_as(name, &Setup { path: "a.go", ..Setup::default() }, &[], text);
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
    example_as(name, &Setup { path: "a.go", params: &params, ..Setup::default() }, &[], text);
}

/// [`example`] as `setup` says, without the variants named in `skipped`.
#[allow(dead_code)]
pub(crate) fn example_as(name: &str, setup: &Setup<'_>, skipped: &[&str], text: &str) {
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example_as(&pack, rule.as_ref(), text, setup);
    let variants: Vec<Variant> = VARIANTS.iter().copied().filter(|(v, _)| !skipped.contains(v)).collect();
    check_variants_as(&pack, rule.as_ref(), text, &variants, setup);
}

/// Changes that keep the meaning of Go code and must keep every finding and its identity.
const VARIANTS: &[Variant] = &[
    ("declarations before", |t| t.replacen("\nfunc ", "\nvar unrelated = 1\n\nfunc ", 1)),
    ("spaces around operators", |t| {
        t.replace(" = ", "  =  ").replace(" && ", "  &&  ").replace(" - ", "  -  ")
    }),
    ("comment lines", |t| t.replace("\n\t", "\n\t// note\n\t")),
    ("blank lines", |t| t.replace("\n\t", "\n\n\t")),
];

/// The Go files below a directory, in a fixed order.
#[allow(dead_code)]
pub(crate) fn go_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            go_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "go") {
            out.push(path);
        }
    }
}

/// Checks a rule of the second phase on annotated example files, and that the variants of
/// every file keep its findings and their identities.
#[allow(dead_code)]
pub(crate) fn project_example(name: &str, files: &[(&str, &str)]) {
    for (path, text) in files {
        let tree = tx0_go::parse(text.as_bytes());
        assert!(tree.errors().is_empty(), "{path} is not valid Go: {:?}", tree.errors());
    }
    let rule = rule(name);
    let packs = [pack_with(Vec::new())];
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

/// [`example`] for a file whose `go.mod` names the version `go`.
#[allow(dead_code)]
pub(crate) fn example_on(name: &str, go: &str, text: &str) {
    example_as(name, &Setup { path: "a.go", project: Some(go), ..Setup::default() }, &[], text);
}

/// [`example`] in a package whose other files declare handles of `database/sql`, with the
/// fact `sql:` and their names, such as `sql:db,tx`.
#[allow(dead_code)]
pub(crate) fn example_in_package(name: &str, handles: &str, text: &str) {
    example_as(name, &Setup { path: "a.go", project: Some(handles), ..Setup::default() }, &[], text);
}

/// The number of findings of the rule `name` on `text` under the `go` line `go`, or without
/// a `go.mod` for `None`.
#[allow(dead_code)]
pub(crate) fn count_on(name: &str, go: Option<&str>, text: &str) -> usize {
    tx0_rule::testing::run_in(&pack_with(Vec::new()), rule(name).as_ref(), text, go).findings.len()
}
