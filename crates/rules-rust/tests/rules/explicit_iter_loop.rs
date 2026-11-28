use crate::common::example;

#[test]
fn explicit_iter_in_for() {
    example(
        "explicit-iter-in-for",
        r#"
fn f(v: &mut Vec<u32>) {
    for x in v.iter() { // want "`&v` iterates the same"
        g(x);
    }
    for x in v.iter().rev() {
        g(x);
    }
}
"#,
    );
}
