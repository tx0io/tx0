use crate::common::example;

#[test]
fn to_string_in_format() {
    example(
        "to-string-in-format",
        r#"
fn f(x: u8, name: &str) -> String {
    println!("{} {}", x.to_string(), name); // want "`x` can be formatted directly"
    format!("{}", x)
}
"#,
    );
}
