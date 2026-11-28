use crate::common::example;

#[test]
fn allocating_fallback() {
    example(
        "allocating-fallback",
        r#"
fn f(o: Option<String>, p: Option<String>, key: &str) -> String {
    let a = o.unwrap_or(format!("no {}", key)); // want "built even when it is not used"
    let b = p.unwrap_or("none".to_string()); // want "`unwrap_or`"
    let c = None.unwrap_or_default();
    let d = Some(1).unwrap_or(0);
    a + &b + &c
}
"#,
    );
}
