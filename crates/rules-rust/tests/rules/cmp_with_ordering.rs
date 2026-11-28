use crate::common::example;

#[test]
fn cmp_compared_with_ordering() {
    example(
        "cmp-compared-with-ordering",
        r#"
use std::cmp::Ordering;

fn f(a: u32, b: u32) -> bool {
    a.cmp(&b) == Ordering::Less // want "a comparison operator says this directly"
}
"#,
    );
}
