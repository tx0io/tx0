mod common;

use common::example;

#[test]
fn prefer_const() {
    example(
        "prefer-const",
        r#"
function total(items: number[]) {
  let count = items.length; // want "`count` is never assigned again"
  let sum = 0;
  for (const item of items) {
    sum += item;
  }
  let { a, b } = { a: 1, b: 2 }; // want "`a` and `b` are never assigned again"
  let [c, d] = [1, 2];
  d = 3;
  let later;
  later = 1;
  for (let key in items) { // want "`key` is never assigned again"
    console.log(key);
  }
  let i = 0, j = 1;
  i++;
  return count + sum + a + b + c + d + later + i + j;
}
"#,
    );
}

mod fixes;

#[test]
fn prefer_const_fixes() {
    use tx0_diagnostics::Applicability::{Safe, Unsafe};
    use tx0_ts::Dialect;
    let text = "let a = 1;\nlet b = 2;\nb++;\nlet { c, d } = obj;\n";
    let (out, applicabilities) = fixes::fixed_in(Dialect::JAVASCRIPT, "prefer-const", text);
    assert_eq!(out, "const a = 1;\nlet b = 2;\nb++;\nconst { c, d } = obj;\n");
    assert_eq!(applicabilities, [Safe, Safe]);
    let (_, applicabilities) = fixes::fixed("prefer-const", text);
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}

#[test]
fn prefer_const_leaves_files_with_hidden_assignments_alone() {
    use tx0_rule::testing::run;
    let pack = tx0_ts_rules::pack_with(tx0_ts::Dialect::JAVASCRIPT, Vec::new());
    let rule = common::rule("prefer-const");
    assert_eq!(run(&pack, rule.as_ref(), "let a = 1;\nf(a);\n").findings.len(), 1);
    assert!(run(&pack, rule.as_ref(), "let a = 1;\neval(code);\n").findings.is_empty());
    assert!(run(&pack, rule.as_ref(), "let a = 1;\nwith (o) { a = 2; }\n").findings.is_empty());
}
