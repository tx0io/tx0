mod common;

use common::example;

#[test]
fn equals_unchecked_cast() {
    example(
        "equals-unchecked-cast",
        r#"
class Point {
  int x;

  @Override
  public boolean equals(Object o) {
    Point p = (Point) o; // want "the argument is cast without checking its type"
    return p.x == x;
  }

  @Override
  public int hashCode() {
    return x;
  }
}

class Size {
  int w;

  @Override
  public boolean equals(Object o) {
    if (!(o instanceof Size)) {
      return false;
    }
    return ((Size) o).w == w;
  }

  @Override
  public int hashCode() {
    return w;
  }
}
"#,
    );
}
