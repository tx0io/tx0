use crate::common::example;

#[test]
fn compared_with_none() {
    example(
        "compared-with-none",
        r#"
fn f(o: Option<u32>) -> bool {
    o == None || o.is_some() // want "`is_none()` checks this directly"
}
"#,
    );
}
