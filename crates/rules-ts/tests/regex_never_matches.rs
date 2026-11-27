mod common;

use common::example;

#[test]
fn regex_never_matches() {
    example(
        "regex-never-matches",
        r#"
const a = /^a[]b$/; // want "`[]` in this pattern matches no character"
const b = new RegExp("x[]"); // want "`[]` in this pattern matches no character"
const c = /[^]/;
const d = /\[\]/;
const e = /[\]]/;
"#,
    );
}
