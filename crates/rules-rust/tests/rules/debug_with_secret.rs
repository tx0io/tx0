use crate::common::example;

#[test]
fn derived_debug_shows_secret() {
    example(
        "derived-debug-shows-secret",
        r#"
#[derive(Debug, Clone)]
struct Login {
    user: String,
    password: String, // want "`password` is printed by the derived `Debug`"
    api_key: SecretString,
}

struct Plain {
    password: String,
}
"#,
    );
}
