mod common;

use common::example;

#[test]
fn let_annotation_repeats_literal() {
    example(
        "let-annotation-repeats-literal",
        r#"
let count: number = 0; // want "the value already gives this variable the type `number`"
let title: string = ""; // want "the type `string`"
const fixed: number = 1;
let mixed: string | number = 1;
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn let_annotation_repeats_literal_fixes() {
    let (out, applicabilities) = fixes::fixed("let-annotation-repeats-literal", "let a: boolean = true;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "let a = true;\n");
}
