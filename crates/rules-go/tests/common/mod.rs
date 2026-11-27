//! What the tests of every Go rule share.

use tx0_go_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Variant, check_example, check_variants};

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists")
}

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
