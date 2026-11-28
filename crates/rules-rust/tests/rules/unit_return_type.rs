use crate::common::example;

#[test]
fn unit_return_type() {
    example(
        "unit-return-type",
        r#"
fn f() -> () {} // want "`-> ()` is the default"
fn g() {}
"#,
    );
}
