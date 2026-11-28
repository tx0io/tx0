use crate::common::example;

#[test]
fn push_formatted_string() {
    example(
        "push-formatted-string",
        r#"
fn f(s: &mut String, x: u32) {
    s.push_str(&format!("{x},")); // want "`write!` appends without the temporary string"
    s.push_str("done");
}
"#,
    );
}
