use crate::common::example;

#[test]
fn identical_match_arms() {
    example(
        "identical-match-arms",
        r#"
fn f(x: u32, o: Option<u32>) -> u32 {
    let a = match x {
        0 => compute(x, 1),
        1 => compute(x, 2),
        2 => compute(x, 1), // want "same body as an earlier one"
        _ => 0,
    };
    let b = match o {
        Some(v) => compute(v, 1),
        None => compute(x, 1),
    };
    a + b
}
"#,
    );
}
