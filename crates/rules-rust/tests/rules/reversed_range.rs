use crate::common::example;

#[test]
fn reversed_range() {
    example(
        "reversed-range",
        r#"
fn f(v: &[u8]) {
    for i in 10..0 { // want "`10..0` is empty"
        g(i);
    }
    for i in 5..=1 { // want "is empty"
        g(i);
    }
    for i in (0..10).rev() {
        g(i);
    }
    let s = &v[2..2];
    let t = &v[1..4];
}
"#,
    );
}
