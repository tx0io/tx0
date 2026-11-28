use crate::common::example;

#[test]
fn let_then_return() {
    example(
        "let-then-return",
        r#"
fn f(x: u32) -> u32 {
    let doubled = x * 2;
    doubled // want "`doubled` is bound only to be returned"
}

fn g(x: u32) -> u64 {
    let wide: u64 = x.into();
    wide
}
"#,
    );
}
