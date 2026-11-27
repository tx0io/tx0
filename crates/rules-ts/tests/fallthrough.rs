mod common;

use common::example;

#[test]
fn fallthrough() {
    example(
        "fallthrough",
        r#"
function run(kind: number, log: (s: string) => void) {
  switch (kind) {
    case 1:
      log("one");
    case 2: // want "the case before `case 2:` runs on into it"
      log("two");
      break;
    case 3:
    case 4:
      log("three or four");
      // falls through
    case 5:
      if (kind) {
        return;
      }
      log("five");
    default: // want "the case before `default:` runs on into it"
      log("other");
  }
  switch (kind) {
    case 1: {
      log("one");
      // fallthrough
    }
    case 2:
      throwError("two");
    case 3:
      if (kind) {
        break;
      } else {
        return;
      }
    case 4:
      log("four");
  }
}

declare function throwError(message: string): never;
"#,
    );
}
