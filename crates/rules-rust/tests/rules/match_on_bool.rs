use crate::common::example;

#[test]
fn match_on_bool() {
    example(
        "match-on-bool",
        r#"
fn f(done: bool, x: u8) -> u8 {
    let a = match done { // want "is an `if`"
        true => 1,
        false => 2,
    };
    let b = match x {
        0 => 1,
        _ => 2,
    };
    let c = match (done, x) {
        (true, 0) => 1,
        _ => 2,
    };
    a + b + c
}
"#,
    );
}
