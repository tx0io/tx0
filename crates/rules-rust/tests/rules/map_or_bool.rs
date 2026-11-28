use crate::common::example;

#[test]
fn map_or_with_bool() {
    example(
        "map-or-with-bool",
        r#"
fn f(o: Option<u32>) -> bool {
    o.map_or(false, |x| x > 1) // want "`is_some_and` says this by name"
        || o.map_or(true, |x| x == 0) // want "`is_none_or` says this by name"
        || o.map_or(0, |x| x) > 2
}
"#,
    );
}
