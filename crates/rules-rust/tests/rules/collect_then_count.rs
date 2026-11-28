use crate::common::example;

#[test]
fn collect_then_count() {
    example(
        "collect-then-count",
        r#"
fn f(v: &[u8]) -> usize {
    let a = v.iter().filter(|x| **x > 2).collect::<Vec<_>>().len(); // want "built only to be measured"
    let b = v.iter().filter(|x| **x > 2).count();
    a + b
}
"#,
    );
}
