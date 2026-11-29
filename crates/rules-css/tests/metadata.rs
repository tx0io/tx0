//! What holds for the packs as a whole: ids, tiers, file handling, and that every rule
//! has a test.

use tx0_config::Tier;
use tx0_css::Dialect;
use tx0_css_rules::{pack_with, packs, rules};
use tx0_rule::testing::run;

#[test]
fn every_rule_has_an_id_in_the_css_package_and_a_summary() {
    let rules = rules();
    for rule in &rules {
        let info = rule.info();
        assert!(info.id.starts_with("tx0/css:"), "{}", info.id);
        assert!(!info.summary.is_empty(), "{}", info.id);
    }
    let mut ids: Vec<&str> = rules.iter().map(|r| r.info().id.as_str()).collect();
    ids.sort_unstable();
    let count = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), count, "rule ids are unique");
    for tier in [Tier::Default, Tier::Recommended, Tier::Strict] {
        assert!(rules.iter().any(|r| r.info().tier == tier), "{tier:?}");
    }
}

#[test]
fn every_rule_has_a_test() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
    let mut tests = String::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            tests.push_str(&std::fs::read_to_string(path).unwrap());
        }
    }
    for rule in rules() {
        let name = rule.info().id.trim_start_matches("tx0/css:").to_owned();
        assert!(tests.contains(&format!("\"{name}\"")), "{name} has no test");
    }
}

#[test]
fn each_dialect_has_its_files() {
    let packs = packs();
    assert!(packs[0].handles("site.css") && !packs[0].handles("site.scss"));
    assert!(packs[1].handles("_vars.scss") && !packs[1].handles("a.less"));
    assert!(packs[2].handles("theme.less"));
    assert!(!packs[0].handles("node_modules/x/a.css"));
}

#[test]
fn minified_and_generated_stylesheets_are_not_checked() {
    let pack = pack_with(Dialect::CSS, Vec::new());
    let rule = rules().into_iter().find(|r| r.info().id == "tx0/css:unknown-unit").unwrap();
    assert_eq!(run(&pack, rule.as_ref(), ".a { width: 1pxx; }\n").findings.len(), 1);
    let minified = format!(".a{{width:1pxx}}{}", ".b{color:red}".repeat(300));
    assert!(run(&pack, rule.as_ref(), &minified).findings.is_empty());
}
