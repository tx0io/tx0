use crate::common::example;

#[test]
fn constant_assertion() {
    example(
        "constant-assertion",
        r#"
fn f(x: u32) {
    assert!(true); // want "`assert!(true)` checks nothing"
    debug_assert!(false, "unreachable"); // want "always panics"
    assert!(x > 0);
}
"#,
    );
}
