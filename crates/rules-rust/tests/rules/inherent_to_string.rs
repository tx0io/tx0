use crate::common::example;

#[test]
fn inherent_to_string() {
    example(
        "inherent-to-string",
        r#"
struct Id(u32);

impl Id {
    fn to_string(&self) -> String { // want "`to_string` is defined by hand"
        format!("id {}", self.0)
    }
}
"#,
    );
}
