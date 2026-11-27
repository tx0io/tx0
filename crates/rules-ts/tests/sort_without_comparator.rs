mod common;

use common::example;

#[test]
fn sort_without_comparator() {
    example(
        "sort-without-comparator",
        r#"
function order(scores: number[], names: string[]) {
  scores.sort(); // want "`sort()` without a compare function orders the elements as strings"
  const sorted = names.toSorted(); // want "`toSorted()` without a compare function"
  return [scores.sort((a, b) => a - b), sorted];
}
"#,
    );
}
