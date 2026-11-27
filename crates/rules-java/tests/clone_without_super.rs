mod common;

use common::example;

#[test]
fn clone_without_super() {
    example(
        "clone-without-super",
        r#"
class Shape implements Cloneable {
  int sides;

  @Override
  public Shape clone() { // want "`clone()` does not call `super.clone()`"
    Shape copy = new Shape();
    copy.sides = sides;
    return copy;
  }
}

final class Square implements Cloneable {
  @Override
  public Square clone() {
    return new Square();
  }
}

class Circle implements Cloneable {
  @Override
  public Circle clone() {
    try {
      return (Circle) super.clone();
    } catch (CloneNotSupportedException e) {
      throw new AssertionError(e);
    }
  }
}
"#,
    );
}
