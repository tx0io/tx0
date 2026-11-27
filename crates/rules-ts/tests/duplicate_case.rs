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

#[test]
fn duplicate_case_bigints() {
    example(
        "duplicate-case",
        r#"
function size(kind: bigint) {
  switch (kind) {
    case 1n:
      return 1;
    case 0x1n: // want "the case `0x1n` repeats an earlier one"
      return 2;
    case 0n:
    case 0b0n: // want "the case `0b0n` repeats an earlier one"
      return 3;
    case 10n:
    case 0o12n: // want "the case `0o12n` repeats an earlier one"
      return 4;
    case 9n:
      return 5;
    default:
      return 0;
  }
}
"#,
    );
}
