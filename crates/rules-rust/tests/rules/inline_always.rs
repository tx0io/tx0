use crate::common::example;

#[test]
fn inline_always() {
    example(
        "inline-always",
        r#"
#[inline(always)] // want "`#[inline(always)]` forces inlining"
fn f() {}

#[inline]
fn g() {}
"#,
    );
}
