use crate::common::example;

#[test]
fn serde_flatten_with_deny_unknown_fields() {
    example(
        "serde-flatten-with-deny-unknown-fields",
        r#"
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    name: String,
    #[serde(flatten)]
    extra: Extra, // want "`flatten` does not work with `deny_unknown_fields`"
}
"#,
    );
}
