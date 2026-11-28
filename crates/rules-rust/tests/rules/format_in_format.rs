use crate::common::example;

#[test]
fn format_inside_format() {
    example(
        "format-inside-format",
        r#"
fn f(a: u32, b: u32) -> String {
    println!("{}", format!("{a}-{b}")); // want "`format!` builds a string only for `println!` to format it again"
    format!("{a}-{b}")
}
"#,
    );
}
