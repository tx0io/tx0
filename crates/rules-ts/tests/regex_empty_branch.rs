mod common;

use common::example;

#[test]
fn regex_empty_branch() {
    example(
        "regex-empty-branch",
        r#"
const a = /jpg|png|/; // want "this pattern has an empty alternative"
const b = /(|-)\d+/; // want "a group in this pattern has an empty alternative"
const c = /a()b/; // want "this pattern has an empty group `()`"
const d = /(?:a|b)?c/;
const e = /a|b/;
"#,
    );
}
