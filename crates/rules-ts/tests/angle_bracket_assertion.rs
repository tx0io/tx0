mod common;

use common::example;

#[test]
fn angle_bracket_assertion() {
    example(
        "angle-bracket-assertion",
        r#"
declare const data: unknown;
const user = <string>data; // want "write this assertion with `as`"
const other = data as string;
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn angle_bracket_assertion_fixes() {
    let (out, applicabilities) = fixes::fixed("angle-bracket-assertion", "const n = <number>x.y;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const n = (x.y as number);\n");
}
