mod common;

use common::example;

#[test]
fn accessor_wrong_field() {
    example(
        "accessor-wrong-field",
        r#"
class Box {
  private int width;
  private int height;

  int getWidth() { // want "`getWidth` returns `height`, not `width`"
    return height;
  }

  int getHeight() {
    return height;
  }

  void setWidth(int w) { // want "`setWidth` sets `height`, not `width`"
    this.height = w;
  }

  void setHeight(int h) {
    this.height = h;
  }
}
"#,
    );
}
