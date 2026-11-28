use crate::common::example;

#[test]
fn needless_return() {
    example(
        "needless-return",
        r#"
fn f(x: u8) -> u8 {
    if x > 1 {
        return 1;
    }
    return x + 1; // want "this `return` is the last statement"
}

fn g(x: u8) -> u8 {
    x
}
"#,
    );
}
