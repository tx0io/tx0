mod common;

use common::project_example;

#[test]
fn field_hides_inherited_field() {
    project_example(
        "field-hides-inherited-field",
        &[
            (
                "src/a/Widget.java",
                r#"
package a;

public class Widget {
  protected String name;
  int size;
  private int hidden;
  public static final String KIND = "widget";
}
"#,
            ),
            (
                "src/a/Button.java",
                r#"
package a;

class Button extends Widget {
  String name; // want "the field `name` hides the field of the same name in `Widget`"
  int size; // want "the field `size` hides the field of the same name in `Widget`"
  int hidden;
  static final String KIND = "button";
}
"#,
            ),
            (
                "src/b/Label.java",
                r#"
package b;

import a.Widget;

class Label extends Widget {
  int size;
}

class Deep extends Label {
  Object name; // want "the field `name` hides the field of the same name in `Widget`"
}
"#,
            ),
        ],
    );
}
