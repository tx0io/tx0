use crate::common::example;

#[test]
fn serde_duplicate_name() {
    example(
        "serde-duplicate-name",
        r#"
#[derive(serde::Deserialize)]
struct User {
    #[serde(rename = "id")]
    user_id: u64,
    id: u64, // want "another field is also serialized as `id`"
    name: String,
}
"#,
    );
}
