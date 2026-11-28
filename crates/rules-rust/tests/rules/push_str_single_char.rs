use crate::common::example;

#[test]
fn push_str_one_char() {
    example(
        "push-str-one-char",
        r#"
fn f(s: &mut String) {
    s.push_str(","); // want "`push(',')` appends the character directly"
    s.push_str(", ");
    s.push(';');
}
"#,
    );
}
