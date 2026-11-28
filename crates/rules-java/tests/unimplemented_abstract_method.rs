mod common;

use common::project_example;

#[test]
fn unimplemented_abstract_method() {
    project_example(
        "unimplemented-abstract-method",
        &[
            (
                "src/shapes/Shape.java",
                r#"
package shapes;

public interface Shape {
  double area();

  double perimeter();

  default String label() {
    return "shape";
  }
}
"#,
            ),
            (
                "src/shapes/Base.java",
                r"
package shapes;

public abstract class Base implements Shape {
  public double perimeter() {
    return 0;
  }

  abstract void draw(int scale);
}
",
            ),
            (
                "src/app/Circle.java",
                r#"
package app;

import shapes.Base;

class Circle extends Base { // want "`Circle` does not implement `area()` of `Shape`"
  void draw(int scale) {}
}

class Square extends Base {
  public double area() {
    return 1;
  }

  void draw(int scale) {}
}

abstract class Partial extends Base {}

class Outside extends java.util.AbstractList<String> {
  public int size() {
    return 0;
  }
}

class Generic implements Comparable<Generic> {
  public int compareTo(Generic other) {
    return 0;
  }
}

class Loose implements Unknown {}
"#,
            ),
        ],
    );
}
