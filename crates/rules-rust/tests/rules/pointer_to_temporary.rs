use crate::common::example;

#[test]
fn pointer_to_temporary() {
    example(
        "pointer-to-temporary",
        r#"
fn f(s: &str) {
    let p = s.to_string().as_ptr(); // want "the pointer points into a temporary"
    let owned = s.to_string();
    let q = owned.as_ptr();
}
"#,
    );
}
