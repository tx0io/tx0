mod common;

use common::example;

#[test]
fn parse_int_radix() {
    example(
        "parse-int-radix",
        r#"
function read(value: string) {
  const a = parseInt(value, 1); // want "a radix of 1 makes `parseInt` return NaN"
  const b = Number.parseInt(value, 40); // want "a radix of 40 makes `parseInt` return NaN"
  return a + b + parseInt(value, 16) + parseInt(value, 0);
}
"#,
    );
}
