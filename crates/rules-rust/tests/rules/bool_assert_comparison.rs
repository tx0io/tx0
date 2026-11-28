use crate::common::example;

#[test]
fn bool_assert_comparison() {
    example(
        "bool-assert-comparison",
        r#"
#[test]
fn t() {
    assert_eq!(ready(), true); // want "`assert!` says this without the literal"
    debug_assert_ne!(false, ready()); // want "`debug_assert!`"
    assert!(ready());
    assert_eq!(count(), 1);
}
"#,
    );
}
