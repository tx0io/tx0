mod common;

use common::example_where_comments_matter;

#[test]
fn collapsible_if() {
    example_where_comments_matter(
        "collapsible-if",
        r#"
class Access {
  void check(boolean a, boolean b) {
    if (a) {
      if (b) { // want "this `if` can be merged with the one around it"
        run();
      }
    }
    if (a) {
      if (b) {
        run();
      } else {
        stop();
      }
    }
    if (a) {
      run();
      if (b) {
        stop();
      }
    }
  }

  void run() {}

  void stop() {}
}
"#,
    );
}
