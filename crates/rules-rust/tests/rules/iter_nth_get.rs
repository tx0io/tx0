use crate::common::example;

#[test]
fn iter_nth_for_get() {
    example(
        "iter-nth-for-get",
        r#"
fn f(v: &[u32], i: usize) -> Option<&u32> {
    v.iter().nth(i) // want "`.get(..)` indexes directly"
}
"#,
    );
}
