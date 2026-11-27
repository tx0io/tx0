mod common;

use common::example;

#[test]
fn class_name_comparison() {
    example(
        "class-name-comparison",
        r#"
class Shapes {
  boolean circle(Object shape) {
    boolean a = shape.getClass().getName().equals("com.example.Circle"); // want "the class is identified by its name"
    boolean b = "Square".equals(shape.getClass().getSimpleName()); // want "the class is identified by its name"
    boolean c = shape.getClass() == String.class;
    return a || b || c;
  }
}
"#,
    );
}
