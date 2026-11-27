mod common;

use common::example;

#[test]
fn equals_overload() {
    example(
        "equals-overload",
        r#"
class Point {
  int x;

  public boolean equals(Point other) { // want "`equals(Point)` overloads `equals(Object)`"
    return other != null && other.x == x;
  }
}

class Size {
  int w;

  public boolean equals(Size other) {
    return other != null && other.w == w;
  }

  @Override
  public boolean equals(Object o) {
    return o instanceof Size && equals((Size) o);
  }

  @Override
  public int hashCode() {
    return w;
  }
}
"#,
    );
}
