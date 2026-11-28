use crate::common::example;

#[test]
fn negated_equality() {
    example(
        "negated-equality",
        r#"
fn f(a: i32, b: i32) -> bool {
    let x = !(a == b); // want "`!=` says this without the negation"
    let y = !(a < b);
    x || y
}
"#,
    );
}
