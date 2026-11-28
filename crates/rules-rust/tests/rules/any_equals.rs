use crate::common::example;

#[test]
fn any_for_contains() {
    example(
        "any-for-contains",
        r#"
fn f(v: &[u32], y: u32) -> bool {
    v.iter().any(|x| *x == y) || v.iter().any(|x| *x > y) // want "`contains` searches for the value directly"
}
"#,
    );
}
