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

function keys(config: Record<string, number>, line: string, url: URL) {
  const names = Object.keys(config).sort();
  const words = line.split(" ").sort();
  const fixed = ["b", "a"].sort();
  url.searchParams.sort();
  const mixed = [3, "a"].sort(); // want "`sort()` without a compare function orders the elements as strings"
  return [names, words, fixed, mixed];
}
"#,
    );
}
