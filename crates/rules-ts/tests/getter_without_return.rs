mod common;

use common::example;

#[test]
fn getter_without_return() {
    example(
        "getter-without-return",
        r#"
class User {
  private first = "";
  get name() { // want "this getter never returns a value"
    this.first.trim();
  }
  get initial() {
    return this.first[0];
  }
  get abstractValue(): number {
    throw new Error("not implemented");
  }
}
const view = {
  get label() { // want "this getter never returns a value"
    const make = () => {
      return "x";
    };
  },
};
"#,
    );
}
