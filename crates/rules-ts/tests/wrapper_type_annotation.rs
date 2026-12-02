mod common;

use common::example;

#[test]
fn wrapper_type_annotation() {
    example(
        "wrapper-type-annotation",
        r#"
function show(
  name: String, // want "`String` is the type of wrapper objects"
  count: Number, // want "`Number` is the type of wrapper objects"
): boolean {
  return name.length > 0 && count > 0;
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn wrapper_type_annotation_fixes() {
    let (out, applicabilities) = fixes::fixed("wrapper-type-annotation", "let a: Boolean = true;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "let a: boolean = true;\n");
}
