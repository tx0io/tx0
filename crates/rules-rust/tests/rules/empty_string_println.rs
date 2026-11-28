use crate::common::example;

#[test]
fn println_of_empty_string() {
    example(
        "println-of-empty-string",
        r#"
fn f() {
    println!(""); // want "`println!` needs no empty string to end a line"
    println!();
    println!("x");
}
"#,
    );
}
