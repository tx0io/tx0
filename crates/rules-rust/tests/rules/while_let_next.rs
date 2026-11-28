use crate::common::example;

#[test]
fn while_let_on_iterator() {
    example(
        "while-let-on-iterator",
        r#"
fn f(v: Vec<u32>) {
    let mut it = v.iter();
    while let Some(x) = it.next() { // want "`for` over `it` does what this `while let` does"
        g(x);
    }
    let mut other = v.iter();
    while let Some(x) = other.next() {
        if *x == 0 {
            other.next();
        }
    }
}
"#,
    );
}
