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

function readHex(value: string) {
  return parseInt(value, 16);
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn parse_int_without_radix_fixes() {
    let (out, applicabilities) = fixes::fixed("parse-int-without-radix", "const n = parseInt(s);\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const n = parseInt(s, 10);\n");
}
