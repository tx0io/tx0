mod common;

use common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"
class Point {
  private int x;
  private int y;
  private volatile int version;
  private final int[] cells = new int[4];

  Point(int x, int yValue) {
    this.x = x;
    this.y = y; // want "`this.y` is assigned to itself"
    x = x; // want "`x` is assigned to itself"
    this.x = this.x; // want "`this.x` is assigned to itself"
    cells[x] = cells[x]; // want "`cells[x]` is assigned to itself"
    version = version;
    y = yValue;
  }

  void move(int dx) {
    int x = dx;
    this.x = x;
    x += x;
    next().x = next().x;
  }

  Point next() {
    return this;
  }
}

class Inheriting extends Point {
  Inheriting() {
    super(1, 2);
  }

  int size;

  void resize(int length) {
    this.size = length;
    this.size = size; // want "`this.size` is assigned to itself"
    this.length = length;
  }
}
"#,
    );
}
