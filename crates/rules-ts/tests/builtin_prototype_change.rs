mod common;

use common::example;

#[test]
fn builtin_prototype_change() {
    example(
        "builtin-prototype-change",
        r#"
Array.prototype.last = function () { // want "this changes `Array.prototype` for all code in the program"
  return this[this.length - 1];
};
Object.defineProperty(String.prototype, "shout", { value: () => "!" }); // want "this changes `String.prototype`"
class Mine {}
Mine.prototype.extra = 1;
"#,
    );
}
