use crate::common::example;

#[test]
fn midpoint_overflow() {
    example(
        "midpoint-overflow",
        r#"
fn f(lo: usize, hi: usize, a: usize, b: usize) -> usize {
    let mid = (lo + hi) / 2; // want "`(lo + hi)` can overflow before the division"
    let safe = lo + (hi - lo) / 2;
    mid + safe + (a + b) / 2
}
"#,
    );
}
