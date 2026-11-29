mod common;

use common::example;

#[test]
fn literal_widening_assertion() {
    example(
        "literal-widening-assertion",
        r#"
const a = "draft" as string; // want "this literal already has the type `string`"
const b = 0 as number; // want "this literal already has the type `number`"
const c = "draft" as const;
const d = "x" as "x";
const style = { ["--gap" as string]: 4 };
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn literal_widening_assertion_fixes() {
    let (out, applicabilities) = fixes::fixed("literal-widening-assertion", "const a = 1 as number;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const a = 1;\n");
}
