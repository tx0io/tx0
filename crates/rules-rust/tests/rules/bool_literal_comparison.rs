use crate::common::example;

#[test]
fn bool_literal_comparison() {
    example(
        "bool-literal-comparison",
        r#"
fn f(done: bool, v: &[u8]) -> bool {
    let a = done == true; // want "`done == true` compares a boolean with a literal"
    let b = false != v.is_empty(); // want "compares a boolean"
    let c = done;
    let d = true == false;
    a && b && c && d
}
"#,
    );
}

#[test]
fn bool_literal_comparison_fixes() {
    use tx0_diagnostics::Applicability;
    let text = "fn f(done: bool, v: &[u8], n: u8) -> bool {\n    let a = v.is_empty() == true;\n    let b = (n > 1) == false;\n    let c = matches!(n, 1 | 2) != false;\n    let d = !(n < 2) == true;\n    a && b && c && d\n}\n";
    let (out, applicabilities) = crate::common::fixed("bool-literal-comparison", text);
    assert_eq!(applicabilities, [Applicability::Safe; 4]);
    assert_eq!(
        out,
        "fn f(done: bool, v: &[u8], n: u8) -> bool {\n    let a = v.is_empty();\n    let b = !(n > 1);\n    let c = matches!(n, 1 | 2);\n    let d = !(n < 2);\n    a && b && c && d\n}\n"
    );
}

#[test]
fn bool_literal_comparison_fix_is_unsafe_without_a_known_bool() {
    use tx0_diagnostics::Applicability;
    // `serde_json::Value` compares with `bool`, and neither `v` nor `!v["x"]` compiles.
    let text = "fn g(v: &serde_json::Value, done: bool, n: u8) -> bool {\n    let a = *v == true;\n    let b = v[\"x\"] == false;\n    let c = done == true;\n    let d = !n == 0 || (!n) == false;\n    a && b && c && d\n}\n";
    let (_, applicabilities) = crate::common::fixed("bool-literal-comparison", text);
    assert_eq!(applicabilities, [Applicability::Unsafe; 4]);
}
