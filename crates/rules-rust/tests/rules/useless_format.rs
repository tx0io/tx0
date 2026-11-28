use crate::common::example;

#[test]
fn useless_format() {
    example(
        "useless-format",
        r#"
fn f(x: u8) -> String {
    let a = format!("plain"); // want "`format!` without arguments"
    let b = format!("{x}");
    let c = format!("{}", x);
    a + &b + &c
}
"#,
    );
}
