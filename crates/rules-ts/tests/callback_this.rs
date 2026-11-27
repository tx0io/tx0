mod common;

use common::example;

#[test]
fn callback_this() {
    example(
        "callback-this",
        r#"
class Report {
  prefix = "> ";
  lines(items: string[]) {
    return items.map(function (item) {
      return this.prefix + item; // want "`this` in this callback is `undefined`"
    });
  }
  bound(items: string[]) {
    return items.map(function (item) {
      return this.prefix + item;
    }, this);
  }
  arrow(items: string[]) {
    return items.map((item) => this.prefix + item);
  }
}
"#,
    );
}
