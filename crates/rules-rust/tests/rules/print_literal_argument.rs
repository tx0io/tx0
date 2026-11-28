use crate::common::example;

#[test]
fn literal_format_argument() {
    example(
        "literal-format-argument",
        r#"
fn f(value: u32) -> String {
    println!("{}: {}", "name", value); // want "this literal could be written into the format string"
    println!("name: {}", value);
    format!("{}", value)
}
"#,
    );
}
