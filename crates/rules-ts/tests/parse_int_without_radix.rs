mod common;

use common::example;

#[test]
fn parse_int_without_radix() {
    example(
        "parse-int-without-radix",
        r#"
function read(value: string) {
  return parseInt(value) + parseInt(value, 10); // want "`parseInt` without a radix"
}
"#,
    );
}

mod fixes;

#[test]
fn parse_int_without_radix_fixes() {
    let (out, _) = fixes::fixed("parse-int-without-radix", "const n = parseInt(s);\n");
    assert_eq!(out, "const n = parseInt(s, 10);\n");
}
