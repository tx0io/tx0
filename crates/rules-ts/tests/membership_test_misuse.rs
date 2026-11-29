mod common;

use common::example;

#[test]
fn membership_test_misuse() {
    example(
        "membership-test-misuse",
        r#"
interface Props {
  id: number;
}
interface DragEvent {
  rangeOffset?: number;
}
function test(key: string, x: unknown) {
  const a = key in "abc"; // want "a primitive, and throws"
  const b = key in ["a", "b"]; // want "`in` tests the indexes of an array, not its values"
  const c = x instanceof "Date"; // want "is not a constructor, so `instanceof` throws"
  const d = x instanceof Props; // want "`Props` is only a type and does not exist at run time"
  const e = x instanceof Date && key in { a: 1 };
  const f = x instanceof DragEvent;
  return [a, b, c, d, e, f];
}
"#,
    );
}
