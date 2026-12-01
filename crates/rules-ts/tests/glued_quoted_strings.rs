mod common;

use common::example;

#[test]
fn glued_quoted_strings() {
    example(
        "glued-quoted-strings",
        r#"
const greeting = "Hello, " + "world"; // want "these two string literals can be written as one"
const label = name + " (" + "draft)"; // want "these two string literals can be written as one"
const long = "first part " +
  "second part";
declare const name: string;
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn glued_quoted_strings_fixes() {
    let (out, applicabilities) = fixes::fixed("glued-quoted-strings", "const a = 'x' + 'y';\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const a = 'xy';\n");
}
