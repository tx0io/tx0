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

#[test]
fn cond_assign_skips_statements_the_parser_recovered_around() {
    let pack = tx0_ts_rules::pack_with(tx0_ts::Dialect::TYPESCRIPT, Vec::new());
    let text = r#"
function find(user: unknown, current: unknown) {
  if (user = current) { // want "`user = current` assigns"
    return 1;
  }
  if (user = current) {
    return );
  }
  )
  if (user = current) {
    return 3;
  }
}
"#;
    tx0_rule::testing::check_example(&pack, common::rule("cond-assign").as_ref(), text);
}
