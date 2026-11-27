mod common;

use common::example;

#[test]
fn inverted_clamp() {
    example(
        "inverted-clamp",
        r#"
class Volume {
  int clamp(int v) {
    int a = Math.min(Math.max(v, 100), 10); // want "always gives the same value"
    int b = Math.max(Math.min(v, 0), 5); // want "always gives the same value"
    int c = Math.min(Math.max(v, 10), 100);
    int d = Math.max(-5, Math.min(v, -10)); // want "always gives the same value"
    return a + b + c + d;
  }
}
"#,
    );
}
