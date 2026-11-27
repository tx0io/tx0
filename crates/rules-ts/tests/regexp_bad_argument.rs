mod common;

use common::example;

#[test]
fn regexp_bad_argument() {
    example(
        "regexp-bad-argument",
        r#"
const a = new RegExp("(\\d+"); // want "the pattern given to `RegExp` is malformed"
const b = RegExp("x", "gg"); // want "the flag `g` is given twice"
const c = new RegExp(".", "q"); // want "`q` is not a flag of regular expressions"
const d = new RegExp("a{2}", "gi");
const e = new RegExp(String.raw`\d`);
"#,
    );
}
