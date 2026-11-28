use crate::common::example;

#[test]
fn flatten_by_identity_closure() {
    example(
        "flatten-by-identity-closure",
        r#"
fn f(v: Vec<Option<u32>>) -> Vec<u32> {
    v.into_iter().filter_map(|x| x).collect() // want "`filter_map` with an identity closure is `flatten()`"
}
"#,
    );
}
