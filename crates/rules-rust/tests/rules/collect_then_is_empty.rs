use crate::common::example;

#[test]
fn collect_to_check_empty() {
    example(
        "collect-to-check-empty",
        r#"
fn f(v: &[u32]) -> bool {
    v.iter().filter(|x| **x > 2).collect::<Vec<_>>().is_empty() // want "`.next().is_none()` answers this"
}
"#,
    );
}
