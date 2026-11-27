mod common;

use common::example;

#[test]
fn loop_update_mismatch() {
    example(
        "loop-update-mismatch",
        r#"
export function grid(rows: number, cols: number) {
  let n = 0;
  for (let i = 0; i < rows; i++) {
    for (let j = 0; j < cols; i++) { // want "the update changes `i`, which the loop's condition does not read"
      n++;
    }
  }
  return n;
}
"#,
    );
}
