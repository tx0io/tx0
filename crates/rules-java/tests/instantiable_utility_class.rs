mod common;

use common::example;

#[test]
fn instantiable_utility_class() {
    example(
        "instantiable-utility-class",
        r#"
class Strings { // want "`Strings` has only static members but can be instantiated"
  static final String EMPTY = "";

  static boolean blank(String s) {
    return s == null || s.isBlank();
  }
}

class Hidden {
  private Hidden() {}

  static int one() {
    return 1;
  }
}

class Mixed {
  int value;

  static int two() {
    return 2;
  }
}
"#,
    );
}
