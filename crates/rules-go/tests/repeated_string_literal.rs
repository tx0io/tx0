mod common;

use common::example;

#[test]
fn repeated_string_literal() {
    example(
        "repeated-string-literal",
        r#"package p

func f(m map[string]string) {
	m["content-type"] = "a"
	m["content-type"] = "b"
	m["content-type"] = "c"
	m["content-type"] = "d" // want "appears 4 times in this file"
	m["x"] = "y"
}
"#,
    );
}
