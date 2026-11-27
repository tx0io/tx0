mod common;

use common::example;

#[test]
fn lost_increment() {
    example(
        "lost-increment",
        r#"
function bump(count: number, other: number) {
  count = count++; // want "the assignment writes back the value from before the increment"
  other = count++;
  return count + other;
}
"#,
    );
}
