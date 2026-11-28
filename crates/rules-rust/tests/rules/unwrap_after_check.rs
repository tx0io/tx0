use crate::common::example;

#[test]
fn unwrap_after_check() {
    example(
        "unwrap-after-check",
        r#"
fn f(x: Option<u32>) -> u32 {
    if x.is_some() {
        return x.unwrap(); // want "`x` was just checked"
    }
    if let Some(v) = x {
        return v;
    }
    0
}
"#,
    );
}
