mod common;

use common::example;

#[test]
fn overridable_call_in_constructor() {
    example(
        "overridable-call-in-constructor",
        r#"
class Widget {
  private final String name;

  Widget(String name) {
    this.name = name;
    init(); // want "the constructor calls the overridable method `init`"
    this.layout(); // want "the constructor calls the overridable method `layout`"
    setup();
  }

  protected void init() {}

  void layout() {}

  private void setup() {}
}

final class Sealed {
  Sealed() {
    init();
  }

  void init() {}
}
"#,
    );
}
