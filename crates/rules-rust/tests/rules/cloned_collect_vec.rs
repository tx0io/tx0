use crate::common::example;

#[test]
fn iter_cloned_collect() {
    example(
        "iter-cloned-collect",
        r#"
fn f(v: &[u32]) -> Vec<u32> {
    v.iter().cloned().collect::<Vec<u32>>() // want "`to_vec()` copies the slice at once"
}
"#,
    );
}
