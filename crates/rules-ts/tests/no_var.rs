mod common;

use common::example;

#[test]
fn no_var() {
    example(
        "no-var",
        r#"
var top = 1; // want "use `let` or `const` instead of `var`"

function run(items: number[]) {
  var total = 0; // want "use `let` or `const` instead of `var`"
  for (var i = 0; i < items.length; i++) { // want "use `let` or `const` instead of `var`"
    total += items[i];
  }
  return total + top;
}

declare var ambient: number;
declare global {
  var injected: string;
}
"#,
    );
}

mod fixes;

#[test]
fn no_var_fixes() {
    use tx0_diagnostics::Applicability::{Safe, Unsafe};
    let text = "\
export {};
var a = 1;
console.log(a);
function f(x: number) {
  var b = x + 1;
  if (x) {
    var c = b;
  }
  g();
  var d = 1;
  function g() {
    return d;
  }
  var e = e || {};
  return [b, c, e];
}
";
    let (_, applicabilities) = fixes::fixed("no-var", text);
    assert_eq!(applicabilities, [Safe, Safe, Unsafe, Unsafe, Unsafe]);
    let (out, applicabilities) = fixes::fixed("no-var", "var a = 1;\n");
    assert_eq!((out.as_str(), applicabilities.as_slice()), ("let a = 1;\n", &[Unsafe][..]));
}

#[test]
fn no_var_skips_declaration_files() {
    use tx0_rule::testing::run;
    let pack = tx0_ts_rules::pack_with(tx0_ts::Dialect::DECLARATION, Vec::new());
    let rule = common::rule("no-var");
    let report = tx0_rule::check_file(
        &pack,
        &[(
            rule.as_ref(),
            &tx0_config::Effective {
                rule: rule.info().id.clone(),
                level: tx0_config::Level::Warning,
                params: std::collections::BTreeMap::new(),
                because: Vec::new(),
            },
        )],
        "types/globals.d.ts",
        "var x: number;\n",
        tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 },
    );
    assert!(report.findings.is_empty());
    assert_eq!(run(&pack, rule.as_ref(), "var x: number;\n").findings.len(), 1);
}
