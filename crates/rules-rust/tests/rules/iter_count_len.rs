use crate::common::example;

#[test]
fn iter_count_for_len() {
    example(
        "iter-count-for-len",
        r#"
fn f(v: &[u8]) -> usize {
    v.iter().count() + v.iter().filter(|x| **x > 0).count() // want "`len()` gives the number of elements directly"
}
"#,
    );
}
