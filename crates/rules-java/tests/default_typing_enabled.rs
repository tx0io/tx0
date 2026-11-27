mod common;

use common::example;

#[test]
fn default_typing_enabled() {
    example(
        "default-typing-enabled",
        r#"
class Json {
  void configure(com.fasterxml.jackson.databind.ObjectMapper mapper) {
    mapper.enableDefaultTyping(); // want "the mapper creates objects of any class the input names"
  }
}
"#,
    );
}
