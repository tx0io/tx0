//! What the tests of every PHP rule share.
#![allow(dead_code)]

use std::fmt::Write as _;

use tx0_php_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{
    Setup, Variant, check_example, check_example_as, check_variants, check_variants_as, run_as,
};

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

/// Checks a rule on an annotated example under the oldest PHP `version`, with its
/// variants; that a later PHP finds the same; and that the PHP `before` it, an empty
/// version and no `composer.json`, which stand for an old PHP, find nothing.
pub(crate) fn example_from(name: &str, version: &str, before: &str, text: &str) {
    let tree = tx0_php::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid PHP: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    let setup = |project| Setup { path: "a.php", project, ..Setup::default() };
    check_example_as(&pack, rule.as_ref(), text, &setup(Some(version)));
    check_variants_as(&pack, rule.as_ref(), text, VARIANTS, &setup(Some(version)));
    let count = |project| run_as(&pack, rule.as_ref(), text, &setup(project)).findings.len();
    assert_eq!(count(Some("8.5")), count(Some(version)), "{name} under 8.5");
    for older in [Some(before), Some(""), None] {
        assert_eq!(count(older), 0, "{name} under {older:?}");
    }
}

fn check(name: &str, text: &str, variants: &[Variant]) {
    let tree = tx0_php::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid PHP: {:?}", tree.errors());
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    check_example(&pack, rule.as_ref(), text);
    check_variants(&pack, rule.as_ref(), text, variants);
}

/// Checks a rule of the second phase on annotated example files, which must be valid PHP,
/// and that the variants of every file keep its findings and their identities.
pub(crate) fn project_example(name: &str, files: &[(&str, &str)]) {
    for (path, text) in files {
        let tree = tx0_php::parse(text.as_bytes());
        assert!(tree.errors().is_empty(), "{path} is not valid PHP: {:?}", tree.errors());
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
