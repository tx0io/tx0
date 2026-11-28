use crate::common::example;

#[test]
fn unwrap_or_else_panic() {
    example(
        "unwrap-or-else-panic",
        r#"
fn f(r: Result<u32, String>, o: Option<u32>) -> u32 {
    let a = r.unwrap_or_else(|_| panic!("no number")); // want "`expect` panics with a message"
    a + o.unwrap_or_else(|| 3)
}
"#,
    );
}
