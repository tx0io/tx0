//! What the tests of every Go rule share.

use tx0_go_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists")
}

#[allow(dead_code)]
pub(crate) fn example(name: &str, text: &str) {
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, VARIANTS);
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
