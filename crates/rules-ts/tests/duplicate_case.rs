mod common;

use common::example;

#[test]
fn duplicate_case() {
    example(
        "duplicate-case",
        r#"
function describe(kind: string | number, item: { code: number }) {
  switch (kind) {
    case "a":
      return 1;
    case 'a': // want "the case `'a'` repeats an earlier one"
      return 2;
    case 1:
    case 1.0: // want "the case `1.0` repeats an earlier one"
      return 3;
    case item.code:
    case item.code: // want "the case `item.code` repeats an earlier one"
      return 4;
    case next():
    case next():
      return 5;
    default:
      return 0;
  }
}

declare function next(): number;
"#,
    );
}
