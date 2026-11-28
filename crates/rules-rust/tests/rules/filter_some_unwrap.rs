use crate::common::example;

#[test]
fn filter_some_then_unwrap() {
    example(
        "filter-some-then-unwrap",
        r#"
fn f(v: Vec<Option<u8>>) -> Vec<u8> {
    v.into_iter().filter(|x| x.is_some()).map(|x| x.unwrap()).collect() // want "`.flatten()` keeps and unwraps"
}
"#,
    );
}
