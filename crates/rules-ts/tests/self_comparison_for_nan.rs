mod common;

use common::example;

#[test]
fn self_comparison_for_nan() {
    example(
        "self-comparison-for-nan",
        r#"
function check(value: number, items: number[]) {
  const nan = value !== value; // want "tests whether `value` is NaN"
  const number = items[0] === items[0]; // want "tests whether `items[0]` is NaN"
  const other = value === items[0] || value < value;
  return nan && number && other;
}
"#,
    );
}

mod fixes;

#[test]
fn self_comparison_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let (out, applicabilities) =
        fixes::fixed("self-comparison-for-nan", "const a = y === y;\nconst b = y != y;\n");
    assert_eq!(out, "const a = !Number.isNaN(y);\nconst b = Number.isNaN(y);\n");
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}

#[test]
fn self_comparison_fixes_only_variables_with_the_global_number() {
    use tx0_rule::testing::run;
    let pack = tx0_ts_rules::pack_with(tx0_ts::Dialect::TYPESCRIPT, Vec::new());
    let rule = common::rule("self-comparison-for-nan");
    let text = "function f(x: number, Number: unknown) {\n  return x !== x;\n}\nconst o = { v: 1 };\nconst a = o.v === o.v;\n";
    let report = run(&pack, rule.as_ref(), text);
    assert_eq!(report.findings.len(), 2);
    assert!(report.findings.iter().all(|f| f.fix.is_none()));
}
