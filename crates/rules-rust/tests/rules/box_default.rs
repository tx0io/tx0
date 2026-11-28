use crate::common::example;

#[test]
fn box_new_default() {
    example(
        "box-new-default",
        r#"
fn f() -> (Box<Vec<u8>>, Box<u8>) {
    (Box::new(Default::default()), Box::new(3)) // want "`Box::default()` says this directly"
}
"#,
    );
}
