use crate::common::example;

#[test]
fn debug_assert_side_effect() {
    example(
        "debug-assert-side-effect",
        r#"
fn f(stack: &mut Vec<u32>, it: &mut std::slice::Iter<u32>) {
    debug_assert!(stack.pop().is_some()); // want "`pop()` in `debug_assert!` happens only in debug builds"
    debug_assert_eq!(it.next(), None); // want "`next()`"
    debug_assert!(!stack.is_empty());
    debug_assert!({
        let mut n = 0;
        n += 1;
        n > 0
    });
    debug_assert_eq!(value.truncate(8), 3);
    assert!(stack.pop().is_some());
}
"#,
    );
}
