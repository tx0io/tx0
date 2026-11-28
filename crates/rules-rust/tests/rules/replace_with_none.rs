use crate::common::example;

#[test]
fn replace_option_with_none() {
    example(
        "replace-option-with-none",
        r#"
fn f(o: &mut Option<u32>) -> Option<u32> {
    std::mem::replace(o, None) // want "`take()` replaces the option with `None`"
}
"#,
    );
}
