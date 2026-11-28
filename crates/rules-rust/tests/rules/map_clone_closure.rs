use crate::common::example;

#[test]
fn map_to_clone() {
    example(
        "map-to-clone",
        r#"
fn f(v: &[String]) -> Vec<String> {
    let a: Vec<String> = v.iter().map(|s| s.clone()).collect(); // want "`.cloned()` clones each element"
    v.iter().map(|s| s.to_uppercase()).collect()
}
"#,
    );
}
