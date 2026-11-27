mod common;

use common::project_example;

#[test]
fn clone_without_cloneable() {
    project_example(
        "clone-without-cloneable",
        &[
            (
                "src/a/Copyable.java",
                r"
package a;

public interface Copyable extends Cloneable {}
",
            ),
            (
                "src/a/Shape.java",
                r#"
package a;

public class Shape {
  @Override
  public Shape clone() { // want "`Shape` calls `super.clone()` but does not implement `Cloneable`"
    try {
      return (Shape) super.clone();
    } catch (CloneNotSupportedException e) {
      throw new AssertionError(e);
    }
  }
}

class Point implements Copyable {
  @Override
  public Point clone() throws CloneNotSupportedException {
    return (Point) super.clone();
  }
}

class Node {
  @Override
  protected Object clone() throws CloneNotSupportedException {
    return super.clone();
  }
}

class Leaf extends Node implements Cloneable {}

class Copy {
  public Copy clone() {
    return new Copy();
  }
}
"#,
            ),
        ],
    );
}
