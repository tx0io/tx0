use crate::common::example;

#[test]
fn leftover_placeholder() {
    example(
        "leftover-placeholder",
        r#"
fn area(shape: u8) -> f64 {
    match shape {
        0 => 1.0,
        1 => todo!(), // want "`todo!` panics when this code runs"
        _ => unimplemented!("shape {}", shape),
    }
}
"#,
    );
}
