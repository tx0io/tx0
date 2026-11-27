use crate::common::example;

#[test]
fn duplicate_condition() {
    example(
        "duplicate-condition",
        r#"
fn f(x: u32) -> u32 {
    if x == 1 {
        1
    } else if x == 2 {
        2
    } else if x == 1 { // want "`x == 1` was already tested in this chain"
        3
    } else if next() {
        4
    } else if next() {
        5
    } else {
        0
    }
}
"#,
    );
}
