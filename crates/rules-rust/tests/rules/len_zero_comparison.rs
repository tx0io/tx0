use crate::common::example;

#[test]
fn len_zero_comparison() {
    example(
        "len-zero-comparison",
        r#"
fn f(v: &[u8], s: &str) -> bool {
    let a = v.len() == 0; // want "`v.is_empty()` says this directly"
    let b = 0 < s.len(); // want "`!s.is_empty()` says this directly"
    let c = v.len() >= 1; // want "`!v.is_empty()`"
    let d = v.len() == 2;
    a && b && c && d
}
"#,
    );
}
