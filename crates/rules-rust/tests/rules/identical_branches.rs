use crate::common::example;

#[test]
fn identical_branches() {
    example(
        "identical-branches",
        r#"
fn f(c: bool, x: u32) -> u32 {
    let a = if c { x + 1 } else { x + 1 }; // want "both branches of this `if` are the same"
    if c {
        g(x);
    } else if x > 2 { // want "both branches"
        g(1);
    } else {
        g(1);
    }
    let b = if c { x } else { x + 1 };
    if c {
    } else {
    }
    let d = if let Some(x) = opt() { g(x) } else { g(x) };
    let d = if let Some(x) = opt() { g(x) } else { g(x) };
    let d = if let Some(x) = opt() { g(x) } else { g(x) };
    a + b
}
"#,
    );
}
