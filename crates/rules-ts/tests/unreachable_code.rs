mod common;

use common::example;

#[test]
fn unreachable_code() {
    example(
        "unreachable-code",
        r#"
function first(items: number[], log: (x: unknown) => void) {
  for (const item of items) {
    if (item) {
      break;
      log(item); // want "this code is never reached"
    }
    continue;
    log("next"); // want "this code is never reached"
  }
  return helper(items);
  function helper(list: number[]) {
    return list;
  }
  var later;
  type Unused = string;
  log("done"); // want "this code is never reached"
  log("again");
}

function fail(message: string): never {
  throw new Error(message);
  return undefined as never; // want "this code is never reached"
}

function guarded(items: number[]) {
  if (items.length) {
    return items;
  }
  return [];
}
"#,
    );
}
