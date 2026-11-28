use crate::common::example;

#[test]
fn double_negation() {
    example(
        "double-negation",
        r#"
fn f(b: bool, x: i32) -> bool {
    let a = !!b; // want "`!!b` negates twice"
    let c = - -x; // want "negates twice"
    let d = !b;
    let e = -(-x) > 0;
    a && c > 0 && d && e
}
"#,
    );
}
