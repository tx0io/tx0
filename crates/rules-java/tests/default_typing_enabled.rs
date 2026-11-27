mod common;

use common::example;

#[test]
fn default_typing_enabled() {
    example(
        "default-typing-enabled",
        r#"
class Json {
  void configure(com.fasterxml.jackson.databind.ObjectMapper mapper) {
    mapper.enableDefaultTyping(); // want "the JSON input decides which class is created"
  }
}
"#,
    );
}

#[test]
fn default_typing_enabled_json_chosen_class() {
    example(
        "default-typing-enabled",
        r#"
import com.fasterxml.jackson.annotation.JsonTypeInfo;
import com.fasterxml.jackson.databind.ObjectMapper;

class Json {
  void setUp(ObjectMapper mapper) {
    mapper.enableDefaultTyping(); // want "the JSON input decides which class is created"
  }

  @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) // want "the JSON input decides"
  abstract static class Shape {}

  @JsonTypeInfo(use = JsonTypeInfo.Id.NAME)
  abstract static class Named {}
}
"#,
    );
}
