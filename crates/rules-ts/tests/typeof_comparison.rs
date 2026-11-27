mod common;

use common::example;

#[test]
fn typeof_comparison() {
    example(
        "typeof-comparison",
        r#"
function check(value: unknown) {
  if (typeof value === "strnig") { // want "`typeof` never gives "strnig"; did you mean "string"?"
    return 1;
  }
  if (typeof value == "undefined" || typeof value === "bigint" || typeof value !== "unknown") {
    return 2;
  }
  if ("nmber" !== typeof value) { // want "did you mean "number"?"
    return 3;
  }
  if (typeof value === undefined) { // want "never `undefined`"
    return 4;
  }
  if (typeof value === "array") { // want "`typeof` never gives "array""
    return 5;
  }
  return typeof value === typeof check;
}
"#,
    );
}
