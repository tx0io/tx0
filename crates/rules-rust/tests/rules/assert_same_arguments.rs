use crate::common::example;

#[test]
fn assert_same_arguments() {
    example(
        "assert-same-arguments",
        r#"
#[test]
fn t() {
    let x = 1;
    assert_eq!(x, x); // want "both arguments of `assert_eq!` are `x`"
    assert_ne!(x + 1, x + 1, "differ"); // want "`assert_ne!`"
    assert_eq!(next(), next());
    assert_eq!(x, 1);
}
"#,
    );
}
