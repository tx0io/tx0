mod common;

use common::example;

#[test]
fn duplicate_key() {
    example(
        "duplicate-key",
        r#"
const settings = {
  name: "a",
  size: 1,
  "name": "b", // want "the key `"name"` is given again"
  1: "one",
  1.0: "again", // want "the key `1.0` is given again"
  get value() { return 1; },
  set value(v) {},
  [computed]: 1,
  [computed]: 2,
};

const merged = { size: 1, ...defaults, size: 2 };
const proto = { __proto__: null, __proto__: Object.prototype };
const shorthand = { size: 1, size }; // want "the key `size` is given again"

let first, second;
({ name: first, name: second } = settings);

declare const computed: string, defaults: object, size: number;
"#,
    );
}
