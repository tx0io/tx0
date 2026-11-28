use crate::common::example;

#[test]
fn approximate_constant() {
    example(
        "approximate-constant",
        r#"
fn area(r: f64) -> f64 {
    let pi = 3.14159; // want "`3.14159` approximates `PI`"
    let e = 2.718_f64; // want "approximates `E`"
    let rounded = 3.1416; // want "approximates `PI`"
    let short = 3.14;
    let other = 3.15159;
    pi * r * r + e + rounded + short + other
}
"#,
    );
}
