use crate::common::example;

#[test]
fn range_check_by_hand() {
    example(
        "range-check-by-hand",
        r#"
fn f(x: u32) -> bool {
    let a = x >= 1 && x < 10; // want "`(1..10).contains(&x)` says this directly"
    let b = x >= 1 && x <= 10; // want "`(1..=10).contains(&x)`"
    let c = x >= 1 && y < 10;
    a || b || c
}
"#,
    );
}
