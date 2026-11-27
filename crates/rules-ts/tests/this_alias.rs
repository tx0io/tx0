mod common;

use common::example;

#[test]
fn this_alias() {
    example(
        "this-alias",
        r#"
class View {
  name = "v";
  render() {
    const self = this; // want "this copies `this` into a variable"
    const { name } = this;
    return () => self.name + name;
  }
}
"#,
    );
}
