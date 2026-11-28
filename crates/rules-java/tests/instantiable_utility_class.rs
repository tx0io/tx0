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

class Tool {
  public static void main(String[] args) {}
}

@Deprecated
class Old {
  static int three() {
    return 3;
  }
}

class Outer {
  private Outer() {}

  static class Helpers { // want "`Helpers` has only static members but can be instantiated"
    static int four() {
      return 4;
    }
  }

  private static class Private {
    static int five() {
      return 5;
    }
  }
}
"#,
    );
}

#[test]
fn instantiable_utility_class_static_holder_instantiable() {
    example(
        "instantiable-utility-class",
        r#"
class Strings { // want "`Strings` has only static members but can be instantiated"
  static final String EMPTY = "";

  static boolean blank(String s) {
    return s.trim().isEmpty();
  }
}

final class Paths {
  private Paths() {}

  static String join(String a, String b) {
    return a + "/" + b;
  }
}
"#,
    );
}
