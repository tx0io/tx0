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
