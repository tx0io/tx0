use crate::common::example;

#[test]
fn long_parameter_list() {
    example(
        "long-parameter-list",
        r#"
fn many(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, h: u8) {} // want "`many` takes 8 parameters, more than 7"

impl S {
    fn seven(&self, a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8) {}
}
"#,
    );
}
