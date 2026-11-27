mod common;

use common::example_where_comments_matter;

#[test]
fn switch_fallthrough() {
    example_where_comments_matter(
        "switch-fallthrough",
        r#"
class Router {
  int route(int code) {
    int r = 0;
    switch (code) {
      case 1:
        r = 10; // want "this `case` runs on into the next one"
      case 2:
        r += 1;
        break;
      case 3:
        r = 5;
        // runs on into the next case
      case 4:
        r *= 2;
        break;
      case 5:
      case 6:
        return 7;
      default:
        r = -1;
    }
    return r;
  }
}
"#,
    );
}
