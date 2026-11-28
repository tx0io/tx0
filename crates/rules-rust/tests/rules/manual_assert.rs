use crate::common::example;

#[test]
fn if_then_panic() {
    example(
        "if-then-panic",
        r#"
fn f(x: u32) {
    if x == 0 { // want "this `if` only panics"
        panic!("zero");
    }
    if x == 1 {
        panic!("one");
    } else {
        g();
    }
}
"#,
    );
}
