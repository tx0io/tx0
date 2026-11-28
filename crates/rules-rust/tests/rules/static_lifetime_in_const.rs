use crate::common::example;

#[test]
fn static_lifetime_in_const() {
    example(
        "static-lifetime-in-const",
        r#"
const NAME: &'static str = "tx0"; // want "`'static` is implied"
static OTHER: &str = "x";
"#,
    );
}
