mod common;

use common::example;

#[test]
fn unsafe_finally() {
    example(
        "unsafe-finally",
        r#"
function read(open: () => string, close: () => void) {
  try {
    return open();
  } finally {
    close();
    return ""; // want "`return` in a `finally` block discards"
  }
}

function loop(items: string[], close: () => void) {
  for (const item of items) {
    try {
      close();
    } finally {
      if (item) {
        continue; // want "`continue` in a `finally` block discards"
      }
      for (const other of items) {
        if (other) break;
      }
      items.forEach(i => { return i; });
      if (!item) throw new Error("closed");
    }
  }
}
"#,
    );
}
