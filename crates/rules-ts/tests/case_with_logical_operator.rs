mod common;

use common::example;

#[test]
fn case_with_logical_operator() {
    example(
        "case-with-logical-operator",
        r#"
export function kind(value: string, isAdmin: boolean, role: string) {
  switch (value) {
    case "a" || "b": // want "this `case` matches only one value"
      return 1;
    case "c":
      return 2;
  }
  switch (true) {
    case isAdmin && role === "x":
      return 3;
  }
  return 0;
}
"#,
    );
}
