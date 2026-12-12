mod common;

use common::example;

#[test]
fn sort_without_comparator() {
    example(
        "sort-without-comparator",
        r#"
function order(scores: number[], names: string[]) {
  scores.sort(); // want "`sort()` without a compare function orders the elements as strings"
  const sorted = names.toSorted();
  return [scores.sort((a, b) => a - b), sorted];
}

function keys(config: Record<string, number>, line: string, url: URL) {
  const names = Object.keys(config).sort();
  const words = line.split(" ").sort();
  const fixed = ["b", "a"].sort();
  url.searchParams.sort();
  const mixed = [3, "a"].sort(); // want "`sort()` without a compare function orders the elements as strings"
  const copy = names;
  const again = copy.sort();
  let ids = [3, 1];
  ids = ids.sort(); // want "`sort()` without a compare function"
  return [names, words, fixed, mixed, again, ids];
}

async function files(fs: { readdir(d: string): Promise<string[]> }, langs: readonly string[]) {
  const entries = (await fs.readdir("x")).sort();
  return [entries, langs.toSorted()];
}
"#,
    );
}
