mod common;

use common::example;

#[test]
fn switch_shape() {
    example(
        "switch-shape",
        r#"
class Days {
  String name(int d) {
    switch (d) { // want "this `switch` has no `default` label"
      case 1:
        return "one";
      case 2:
        return "two";
      case 3:
        return "three";
    }
    switch (d) { // want "the `default` label is not the last one"
      default:
        return "?";
      case 1:
        return "one";
      case 2:
        return "two";
    }
  }

  void shape(Object o) {
    switch (o) {
      case Integer i -> System.out.println(i);
      case String s -> System.out.println(s);
      case null -> System.out.println("none");
      case Object other -> System.out.println(other);
    }
  }

  void tiny(int d) {
    switch (d) { // want "fewer than three labels"
      case 1:
        break;
      default:
        break;
    }
  }
}
"#,
    );
}
