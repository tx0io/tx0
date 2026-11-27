mod common;

use common::example;

#[test]
fn reflective_class_load() {
    example(
        "reflective-class-load",
        r#"
class Plugins {
  Object load(String name, ClassLoader loader) throws Exception {
    Class<?> a = Class.forName(name); // want "the class to load is chosen at run time"
    Class<?> b = Class.forName("java.util.ArrayList");
    Class<?> c = loader.loadClass(name); // want "the class to load is chosen at run time"
    return a;
  }
}
"#,
    );
}

#[test]
fn reflective_class_load_dynamic_class_loading() {
    example(
        "reflective-class-load",
        r#"
class Plugins {
  Object load(String name) throws Exception {
    Class.forName("org.postgresql.Driver");
    return Class.forName(name); // want "the class to load is chosen at run time"
  }
}
"#,
    );
}
