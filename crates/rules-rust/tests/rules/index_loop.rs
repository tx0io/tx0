use crate::common::example;

#[test]
fn loop_over_indices() {
    example(
        "loop-over-indices",
        r#"
fn f(v: &[u32]) -> u32 {
    let mut sum = 0;
    for i in 0..v.len() { // want "the loop only reads `v[i]`"
        sum += v[i];
    }
    for i in 0..v.len() {
        sum += v[i] * i as u32;
    }
    sum
}
"#,
    );
}
