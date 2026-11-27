mod common;

use common::example;

#[test]
fn cond_assign() {
    example(
        "cond-assign",
        r#"
function find(user: { admin: boolean } | null, current: { admin: boolean }, queue: number[]) {
  if (user = current) { // want "`user = current` assigns; did you mean to compare?"
    return 1;
  }
  let size = 0;
  while (size = 0) { // want "`size = 0` assigns"
    size++;
  }
  let item;
  while (item = queue.shift()) {
    size += item;
  }
  if ((user = current)) {
    return 2;
  }
  for (; size = current.admin ? 1 : 0;) {
    break;
  }
  return size;
}
"#,
    );
}
