use crate::common::example;

#[test]
fn nested_option() {
    example(
        "nested-option",
        r#"
fn f(x: Option<Option<u8>>) -> Option<u8> { // want "two kinds of `None`"
    x.flatten()
}
"#,
    );
}
