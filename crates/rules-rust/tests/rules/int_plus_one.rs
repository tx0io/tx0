use crate::common::example;

#[test]
fn comparison_with_plus_one() {
    example(
        "comparison-with-plus-one",
        r#"
fn f(x: i32, y: i32) -> bool {
    let a = x >= y + 1; // want "`>` says this without adding 1"
    let b = x + 1 <= y; // want "`<` says this without adding 1"
    let c = x >= y + 2;
    a || b || c
}
"#,
    );
}
