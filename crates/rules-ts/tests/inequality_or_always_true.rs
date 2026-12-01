mod common;

use common::example;

#[test]
fn inequality_or_always_true() {
    example(
        "inequality-or-always-true",
        r#"
export function f(mode: string, x: unknown, n: number, o: { type: string }) {
  if (mode !== "read" || mode !== "write") { // want "every value differs from one of the two"
    throw new Error("bad mode");
  }
  if (x !== null || x !== undefined) { // want "every value differs"
    return 1;
  }
  if (ready || o.type != "a" || o.type != "b") { // want "every value differs"
    return 2;
  }
  if (typeof x !== "string" || typeof x !== "number") { // want "every value differs"
    return 3;
  }
  if (x != null || x != undefined) {
    return 4;
  }
  if (mode !== "read" && mode !== "write") {
    return 5;
  }
  if (mode !== "read" || n !== 2) {
    return 6;
  }
  if (n != 1 || n != "1") {
    return 7;
  }
  return mode === "a" || mode === "b";
}
declare const ready: boolean;
"#,
    );
}
