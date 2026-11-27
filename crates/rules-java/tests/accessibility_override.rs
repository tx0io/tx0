mod common;

use common::example;

#[test]
fn accessibility_override() {
    example(
        "accessibility-override",
        r#"
import java.lang.reflect.Field;

class Peek {
  Object read(Field field, Object target) throws Exception {
    field.setAccessible(true); // want "the access checks of this member are switched off"
    field.setAccessible(false);
    return field.get(target);
  }
}
"#,
    );
}
