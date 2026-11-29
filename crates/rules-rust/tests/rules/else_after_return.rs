use crate::common::example;

#[test]
fn else_after_early_exit() {
    example(
        "else-after-early-exit",
        r#"
fn f(x: u32) -> u32 {
    if x == 0 {
        return 1;
    } else { // want "the `if` branch always leaves"
        g(x);
    }
    let y = if x > 1 { 2 } else { 3 };
    y
}
"#,
    );
}
