//! The rules of the JSON pack. JSON has no comments, so the expected findings are listed
//! beside each example rather than marked in it.

use tx0_yaml_rules::{json_pack_with, json_rules};

/// The line and message of each finding of `json:duplicate-key` on `text` at `path`.
fn findings(path: &str, text: &str) -> Vec<(u32, String)> {
    let rule =
        json_rules().into_iter().find(|r| r.info().id == "tx0/json:duplicate-key").expect("rule exists");
    let report = tx0_rule::testing::run_as(
        &json_pack_with(Vec::new()),
        rule.as_ref(),
        text,
        &tx0_rule::testing::Setup { path, ..tx0_rule::testing::Setup::default() },
    );
    let lines = tx0_diagnostics::LineIndex::new(text);
    report.findings.iter().map(|f| (lines.position(text, f.span.start).line + 1, f.message.clone())).collect()
}

#[test]
fn duplicate_key() {
    let text = r#"{
  "name": "app",
  "scripts": {"build": "tsc", "test": "jest", "build": "vite build"},
  "version": "1.0.0",
  "items": [{"id": 1, "id": 2}, {"id": 3}],
  "name": "other",
  "Name": "case differs",
  "ab": "escaped",
  "ab": "same key once decoded",
  "nested": {"name": "a key of another object"},
  "": 1,
  "": 2
}
"#;
    let found = findings("package.json", text);
    let expected: Vec<(u32, String)> = [
        (3, "`build` is a key of this object already; one value is lost"),
        (5, "`id` is a key of this object already; one value is lost"),
        (6, "`name` is a key of this object already; one value is lost"),
        (9, "`ab` is a key of this object already; one value is lost"),
        (12, "`` is a key of this object already; one value is lost"),
    ]
    .into_iter()
    .map(|(l, m)| (l, m.to_owned()))
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn compact_and_tab_indented_json() {
    assert_eq!(findings("a.json", "{\"a\":1,\"b\":{\"c\":true},\"a\":null}").len(), 1);
    assert_eq!(
        findings("a.json", "{\n\t\"a\": 1,\n\t\"b\": [\n\t\t1,\n\t\t2\n\t],\n\t\"a\": 2\n}\n").len(),
        1
    );
    assert_eq!(findings("a.json", "[{\"k\": \"v\"}, {\"k\": \"w\"}]").len(), 0);
    // A trailing comma, as some tools accept, still leaves the keys in place.
    assert_eq!(findings("a.json", "{\"a\": 1, \"a\": 2,}").len(), 1);
}

#[test]
fn files_that_are_not_plain_json_are_left_alone() {
    // Comments, as in the configuration of some tools.
    assert!(findings("tsconfig.json", "{\n  // the target\n  \"a\": 1,\n  \"a\": 2\n}\n").is_empty());
    // YAML saved under the wrong name.
    assert!(findings("a.json", "a: 1\na: 2\n").is_empty());
    // Test inputs are often wrong on purpose.
    assert!(findings("tests/fixtures/dup.json", "{\"a\": 1, \"a\": 2}").is_empty());
}

#[test]
fn lock_files_and_installed_packages_are_skipped() {
    let pack = json_pack_with(Vec::new());
    assert!(pack.handles("src/config.json"));
    assert!(!pack.handles("package-lock.json"));
    assert!(!pack.handles("web/node_modules/x/package.json"));
}
