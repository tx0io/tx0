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
    assert_eq!(applicabilities, [Applicability::Unsafe; 4]);
    assert_eq!(
        out,
        "fn f(done: bool, v: &[u8], n: u8) -> bool {\n    let a = v.is_empty();\n    let b = !(n > 1);\n    let c = matches!(n, 1 | 2);\n    let d = !(n < 2);\n    a && b && c && d\n}\n"
    );
}

#[test]
fn bool_literal_comparison_leaves_values_of_unknown_type_alone() {
    // `serde_json::Value` compares with `bool`, and neither `v` nor `!v["x"]` compiles.
    crate::common::example(
        "bool-literal-comparison",
        r#"
fn g(v: &serde_json::Value, items: &[serde_json::Value], done: bool, n: u8) -> bool {
    let a = *v == true;
    let b = v["x"] == false;
    let found = items.iter().find(|t| t["outside"] == true);
    let flag = v.get("f").is_some();
    let c = flag == true; // want "compares a boolean"
    let mut ok = false;
    ok = ok || n > 1;
    let d = ok != false; // want "compares a boolean"
    let shadowed = 1;
    let shadowed = shadowed > 0;
    let e = shadowed == true;
    let unknown = v.as_bool();
    let f = unknown == Some(true);
    let g = done == false; // want "compares a boolean"
    a && b && found.is_some() && c && d && e && f && g
}
"#,
    );
}
