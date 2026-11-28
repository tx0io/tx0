use crate::common::example;

#[test]
fn eager_expect_message() {
    example(
        "eager-expect-message",
        r#"
fn f(m: &std::collections::HashMap<String, u32>, key: &str) -> u32 {
    let a = *m.get(key).expect(&format!("no {}", key)); // want "formatted even when `expect` succeeds"
    let b = *m.get(key).expect("present");
    a + b
}
"#,
    );
}
