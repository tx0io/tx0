//! The maintainability metrics, each with a low limit set through its parameter where the
//! default would need a long example.

mod common;

use common::{example, rule};
use tx0_config::{Effective, Level, ParamValue};
use tx0_diagnostics::suppress::Date;
use tx0_rule::check_file;
use tx0_ts::Dialect;
use tx0_ts_rules::pack_with;

/// The messages of a rule's findings on `text` with the integer parameter `max` set.
fn with_max(name: &str, max: i64, text: &str) -> Vec<(u32, String)> {
    let rule = rule(name);
    let info = rule.info();
    let mut params: std::collections::BTreeMap<String, ParamValue> =
        info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect();
    params.insert("max".into(), ParamValue::Integer(max));
    let effective = Effective { rule: info.id.clone(), level: Level::Warning, params, because: Vec::new() };
    let pack = pack_with(Dialect::TYPESCRIPT, Vec::new());
    let today = Date { year: 2026, month: 1, day: 1 };
    let report = check_file(&pack, &[(rule.as_ref(), &effective)], "a.ts", text, today);
    let lines = tx0_diagnostics::LineIndex::new(text);
    report.findings.into_iter().map(|f| (lines.position(text, f.span.start).line + 1, f.message)).collect()
}

/// The texts made by `line` for 0 to `n - 1`, joined.
fn repeat(n: usize, line: impl Fn(usize) -> String) -> String {
    (0..n).fold(String::new(), |mut out, i| {
        out.push_str(&line(i));
        out
    })
}

#[test]
fn long_function() {
    example(
        "long-function",
        &format!(
            "function short() {{\n  return 1;\n}}\n\nfunction long() {{ // want \"`long` has 82 lines of code, more than 80\"\n{}}}\n",
            "  call();\n".repeat(80)
        ),
    );
    let text = "const f = () => {\n  a();\n\n  // b();\n  c();\n};\nclass K {\n  m() {\n    a();\n  }\n}\n";
    assert_eq!(with_max("long-function", 3, text), [(1, "`f` has 4 lines of code, more than 3".to_owned())]);
}

#[test]
fn too_many_parameters() {
    example(
        "too-many-parameters",
        r#"
function few(a: number, b: number) {
  return a + b;
}
function many(a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) { // want "`many` takes 8 parameters, more than 7"
  return a + b + c + d + e + f + g + h;
}
function withThis(this: Window, a: number, b: number, c: number, d: number, e: number, f: number, g: number) {
  return a + b + c + d + e + f + g;
}
declare function signature(a: 1, b: 2, c: 3, d: 4, e: 5, f: 6, g: 7, h: 8): void;
"#,
    );
    let text =
        "const add = (a, b, ...rest) => a;\nclass K {\n  constructor(private a: number, b = 1) {}\n}\n";
    assert_eq!(
        with_max("too-many-parameters", 2, text),
        [(1, "`add` takes 3 parameters, more than 2".to_owned())]
    );
}

#[test]
fn deep_nesting() {
    example(
        "deep-nesting",
        r#"
function walk(items: number[][], ok: boolean) {
  for (const row of items) {
    if (ok) {
      while (row.length) {
        try {
          if (row.pop()) { // want "this `if` is nested inside 4 other control statements"
            if (ok) {
              return 1;
            }
          }
        } catch {
          return 2;
        }
      }
    } else if (row.length > 1) {
      return 3;
    }
  }
  return 0;
}
function flat(a: number) {
  if (a === 1) {
    return 1;
  } else if (a === 2) {
    return 2;
  } else if (a === 3) {
    return 3;
  } else if (a === 4) {
    return 4;
  } else if (a === 5) {
    return 5;
  }
  return 0;
}
"#,
    );
    let text = "if (a) {\n  items.forEach(() => {\n    if (b) {\n      c();\n    }\n  });\n}\n";
    assert!(with_max("deep-nesting", 1, text).is_empty());
    assert_eq!(with_max("deep-nesting", 0, text).len(), 2);
}

#[test]
fn cyclomatic_complexity() {
    let text = "function pick(a, b) {\n  if (a && b) {\n    return a ?? b;\n  }\n  for (;;) {}\n  switch (a) {\n    case 1:\n    case 2:\n    default:\n  }\n  return () => (a ? 1 : 2);\n}\n";
    // One for the function, `if`, `&&`, `??`, `for` and two cases.
    assert_eq!(
        with_max("cyclomatic-complexity", 6, text),
        [(1, "`pick` has 7 paths through it, more than 6".to_owned())]
    );
    assert!(with_max("cyclomatic-complexity", 7, text).is_empty());
    example(
        "cyclomatic-complexity",
        &format!(
            "function choose(x: number) {{ // want \"`choose` has 21 paths through it, more than 20\"\n{}  return 0;\n}}\n",
            repeat(20, |i| format!("  if (x === {i}) {{\n    return {i};\n  }}\n"))
        ),
    );
}

#[test]
fn nesting_weighted_complexity() {
    let text = r"function score(items, flag) {
  for (const item of items) {
    if (item && flag && item.ok) {
      return 1;
    } else if (flag || item) {
      return 2;
    } else {
      outer: while (item) {
        break outer;
      }
    }
  }
  return 0;
}
";
    // for 1, if 1+1, && run 1, else if 1, || run 1, else 1, while 1+2, labeled break 1.
    assert_eq!(
        with_max("nesting-weighted-complexity", 10, text),
        [(1, "`score` has a nesting-weighted complexity of 11, more than 10".to_owned())]
    );
    assert!(with_max("nesting-weighted-complexity", 11, text).is_empty());
    let mixed = "function m(a, b, c, d) {\n  return a && b || c && d;\n}\n";
    assert_eq!(with_max("nesting-weighted-complexity", 2, mixed).len(), 1);
    assert!(with_max("nesting-weighted-complexity", 3, mixed).is_empty());
    example(
        "nesting-weighted-complexity",
        r#"
function deep(a: number[][][]) { // want "`deep` has a nesting-weighted complexity of 28, more than 25"
  for (const x of a) {
    for (const y of x) {
      for (const z of y) {
        if (z.length) {
          while (z.pop()) {
            if (z.length > 2) {
              if (z.length > 3) {
                return 1;
              }
            }
          }
        }
      }
    }
  }
  return 0;
}
function callbacks(a: number[]) {
  return a.map((x) => (x ? 1 : 2));
}
"#,
    );
}

#[test]
fn complex_condition() {
    example(
        "complex-condition",
        r#"
function check(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean, f: boolean) {
  if (a && b && c && d && e) {
    return 1;
  }
  if ((a || b) && (c || d) && (e || f)) { // want "this expression has 5 logical operators, more than 4"
    return 2;
  }
  return call(a && b && c, d || e || f) ?? 0;
}
declare function call(x: boolean, y: boolean): number | null;
"#,
    );
}

#[test]
fn too_many_returns() {
    example(
        "too-many-returns",
        r#"
function grade(score: number) { // want "`grade` returns from 6 places, more than 5"
  if (score > 90) return "A";
  if (score > 80) return "B";
  if (score > 70) return "C";
  if (score > 60) return "D";
  if (score > 50) return "E";
  return "F";
}
function outer(items: number[]) {
  items.forEach((x) => {
    if (x) return;
  });
  if (items.length) return 1;
  return 0;
}
"#,
    );
}

#[test]
fn long_file() {
    let text = "// header\n\nconst a = 1;\nconst b = 2;\n\n/* block\n comment */\nfunction f() {\n  return `x\ny`;\n}\n";
    assert_eq!(
        with_max("long-file", 5, text),
        [(1, "this file has 6 lines of code, more than 5".to_owned())]
    );
    assert!(with_max("long-file", 6, text).is_empty());
    assert!(with_max("long-file", 1000, text).is_empty());
}

#[test]
fn too_many_cases() {
    let cases = repeat(31, |i| format!("    case {i}:\n"));
    example(
        "too-many-cases",
        &format!(
            "function f(x: number) {{\n  switch (x) {{ // want \"this switch has 31 cases, more than 30\"\n{cases}    default:\n      return 1;\n  }}\n  switch (x) {{\n    case 1:\n      return 2;\n  }}\n  return 0;\n}}\n"
        ),
    );
}

#[test]
fn deep_function_nesting() {
    example(
        "deep-function-nesting",
        r#"
function level1() {
  return () => {
    return function level3() {
      return {
        level4() {
          return () => {
            return () => 6; // want "this function is nested inside 5 other functions"
            return 7;
          };
        },
      };
    };
  };
}
"#,
    );
}

#[test]
fn long_line() {
    let long_code = format!(
        "const value = compute({});",
        (0..50).map(|i| format!("a{i}")).collect::<Vec<_>>().join(", ")
    );
    let long_string = format!("const url = \"https://example.com/{}\";", "x".repeat(200));
    let long_comment = format!("const x = 1; // {}", "y".repeat(200));
    example(
        "long-line",
        &format!(
            "{long_code} // want \"this line is longer than 180 characters\"\n{long_string}\n{long_comment}\nconst short = 1;\n"
        ),
    );
}

#[test]
fn too_many_members() {
    let members = repeat(41, |i| format!("  m{i}() {{\n    return {i};\n  }}\n"));
    example(
        "too-many-members",
        &format!(
            "class Big {{ // want \"this class declares 41 members, more than 40\"\n{members}}}\nclass Small {{\n  a = 1;\n}}\n"
        ),
    );
}

#[test]
fn long_file_example() {
    // A declaration that a variant puts before is a line of code too.
    let params = [("max", ParamValue::Integer(2))];
    let setup =
        tx0_rule::testing::Setup { path: "a.ts", params: &params, ..tx0_rule::testing::Setup::default() };
    common::example_in(
        "long-file",
        Dialect::TYPESCRIPT,
        &setup,
        &["declarations before"],
        "export const a = 1; // want \"this file has 3 lines of code, more than 2\"\nexport const b = 2;\n\n// comments are not counted\nexport const c = 3;\n",
    );
}
