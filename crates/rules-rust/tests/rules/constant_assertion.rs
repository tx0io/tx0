use crate::common::example;

#[test]
fn constant_assertion() {
    example(
        "constant-assertion",
        r#"
fn f(x: u32) {
    assert!(true); // want "`assert!(true)` checks nothing"
    assert!(false, "unreachable"); // want "always panics"
    // Stops debug builds only; release builds go on to the code after it.
    debug_assert!(false, "unexpected state");
    debug_assert!(true); // want "`debug_assert!(true)` checks nothing"
    assert!(x > 0);
}
"#,
    );
}
