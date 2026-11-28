use crate::common::example;

#[test]
fn extend_from_cloned_iter() {
    example(
        "extend-from-cloned-iter",
        r#"
fn f(v: &mut Vec<u8>, s: &[u8]) {
    v.extend(s.iter().cloned()); // want "`extend_from_slice` copies the slice at once"
    v.extend_from_slice(s);
}
"#,
    );
}
