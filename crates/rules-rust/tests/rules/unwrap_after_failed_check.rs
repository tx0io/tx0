use crate::common::example;

#[test]
fn unwrap_after_failed_check() {
    example(
        "unwrap-after-failed-check",
        r#"
fn f(x: Option<u32>, r: Result<u32, String>) -> u32 {
    if x.is_none() {
        return x.unwrap(); // want "this always panics"
    }
    if !r.is_ok() {
        g(r.expect("ok")); // want "always panics"
    }
    if r.is_ok() {
        g(r.unwrap_err()); // want "always panics"
    }
    if x.is_some() {
        return x.unwrap();
    }
    0
}
"#,
    );
}
