use crate::common::example;

#[test]
fn filter_map_then_next() {
    example(
        "filter-map-then-next",
        r#"
fn f(v: &[&str]) -> Option<u32> {
    v.iter().filter_map(|s| s.parse().ok()).next() // want "`.filter_map(..).next()` is `.find_map(..)`"
}
"#,
    );
}
