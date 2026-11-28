use crate::common::example;

#[test]
fn while_true() {
    example(
        "while-true",
        r#"
fn f() {
    while true { // want "`loop` is the endless loop"
        g();
    }
    loop {
        g();
    }
}
"#,
    );
}
