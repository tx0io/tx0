use crate::common::example;

#[test]
fn static_mut() {
    example(
        "static-mut",
        r#"
static mut COUNTER: u32 = 0; // want "`COUNTER` is a `static mut`"
static LIMIT: u32 = 10;
"#,
    );
}
