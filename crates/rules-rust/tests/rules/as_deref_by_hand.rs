use crate::common::example;

#[test]
fn as_deref_by_hand() {
    example(
        "as-deref-by-hand",
        r#"
fn f(o: &Option<String>) -> Option<&str> {
    o.as_ref().map(|s| s.as_str()) // want "`.as_deref()` says this directly"
}
"#,
    );
}
