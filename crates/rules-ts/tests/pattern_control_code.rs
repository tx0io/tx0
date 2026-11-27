mod common;

use common::example;

#[test]
fn pattern_control_code() {
    example(
        "pattern-control-code",
        r#"
const a = /\x1b\[0m/; // want "this pattern matches a control character"
const b = new RegExp("\u0000"); // want "this pattern matches a control character"
const c = /[\x00-\x7f]/;
const d = /\t\n/;
"#,
    );
}
