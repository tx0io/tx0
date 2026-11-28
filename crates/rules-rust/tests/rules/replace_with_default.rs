use crate::common::example;

#[test]
fn replace_with_default() {
    example(
        "replace-with-default",
        r#"
fn f(v: &mut Vec<u8>, s: &mut String) {
    let old = std::mem::replace(v, Vec::new()); // want "`mem::take(v)` does this"
    let t = std::mem::replace(s, Default::default()); // want "`mem::take(s)`"
    let u = std::mem::replace(s, String::from("x"));
}
"#,
    );
}
