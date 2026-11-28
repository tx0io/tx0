use crate::common::example;

#[test]
fn map_then_flatten() {
    example(
        "map-then-flatten",
        r#"
fn f(v: &[&str]) -> Vec<char> {
    v.iter().map(|s| s.chars()).flatten().collect() // want "`.map(..).flatten()` is `.flat_map(..)`"
}
"#,
    );
}
