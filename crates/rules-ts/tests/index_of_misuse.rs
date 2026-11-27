mod common;

use common::example;

#[test]
fn index_of_misuse() {
    example(
        "index-of-misuse",
        r#"
function find(name: string, values: number[]) {
  if (name.indexOf(" ") > 0) { // want "> 0` misses a match at index 0"
    return 1;
  }
  const i = values.indexOf(NaN); // want "`indexOf` never finds NaN"
  return name.indexOf(" ") >= 0 || i > 0;
}
"#,
    );
}
