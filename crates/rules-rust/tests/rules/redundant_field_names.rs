use crate::common::example;

#[test]
fn redundant_field_name() {
    example(
        "redundant-field-name",
        r#"
struct Point {
    x: i32,
    y: i32,
}

fn f(x: i32, y: i32) -> Point {
    let a = Point { x: x, y }; // want "`x: x` can be written `x`"
    Point { x, y: y + 1 }
}
"#,
    );
}
