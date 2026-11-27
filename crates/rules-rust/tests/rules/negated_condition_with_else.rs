use crate::common::example;

#[test]
fn negated_condition_with_else() {
    example(
        "negated-condition-with-else",
        r#"
fn f(ready: bool, x: u32) {
    if !ready { // want "negated although the `if` has an `else`"
        a();
    } else {
        b();
    }
    if x != 0 { // want "negated"
        a();
    } else {
        b();
    }
    if !ready {
        a();
    }
    if !ready {
        a();
    } else if x > 1 {
        b();
    }
}
"#,
    );
}
