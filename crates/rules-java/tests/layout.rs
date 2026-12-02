//! The rules on layout and source files: indentation, braces, line breaks, literals as
//! written, packages and imports.

mod common;
mod fixes;

use common::{example, example_where_comments_matter, rule};
use tx0_config::Effective;
use tx0_diagnostics::Applicability::Unsafe;
use tx0_diagnostics::suppress::Date;
use tx0_java_rules::pack_with;
use tx0_rule::testing::{check_example, run};

/// The messages of a rule on a file with the given path.
fn messages_at(name: &str, path: &str, text: &str) -> Vec<String> {
    let rule = rule(name);
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: info.level,
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let pack = pack_with(Vec::new());
    let analysis = tx0_rule::analyze(&pack, &[(rule.as_ref(), &effective)], path, text);
    let report = tx0_rule::finish(analysis, path, Date { year: 2026, month: 1, day: 1 });
    report.findings.into_iter().map(|f| f.message).collect()
}

#[test]
fn tab_indentation() {
    example(
        "tab-indentation",
        "class Tabs {\n\tint size; // want \"indented with a tab\"\n\tint count;\n  String text = \"\t\";\n}\n",
    );
    example("tab-indentation", "class Spaces {\n  int size;\n}\n");
}

#[test]
fn missing_final_newline() {
    let pack = pack_with(Vec::new());
    let rule = rule("missing-final-newline");
    let report = run(&pack, rule.as_ref(), "class A {\n}");
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].fix.as_ref().map(|f| f.applicability), Some(Unsafe));
    assert!(run(&pack, rule.as_ref(), "class A {\n}\n").findings.is_empty());
    assert!(run(&pack, rule.as_ref(), "").findings.is_empty());
}

#[test]
fn statements_on_one_line() {
    example(
        "shared-statement-line",
        r#"
class Lines {
  int run(int a) {
    int b = a; int c = b; // want "shares a line"
    if (a > 0) { b++; return b; } // want "shares a line"
    switch (a) {
      case 1: c++; break; // want "shares a line"
      default:
        c--;
    }
    return c;
  }
}
"#,
    );
}

#[test]
fn end_of_line_comment() {
    example_where_comments_matter(
        "end-of-line-comment",
        r#"
class Notes {
  int size = 3; // want "end of a line of code"
  // a comment of its own
  int count;
  int other; /* a block comment */
}
"#,
    );
}

#[test]
fn brace_position() {
    example(
        "brace-position",
        r#"
class Braces
{ // want "stands on its own line"
  void run(boolean ready) {
    if (ready)
    { // want "stands on its own line"
      run(false);
    }
    Runnable task = () ->
    {
      run(true);
    };
  }
}
"#,
    );
}

#[test]
fn keyword_after_brace() {
    example(
        "keyword-after-brace",
        r#"
class Else {
  void run(boolean ready) {
    if (ready) {
      run(false);
    }
    else { // want "starts a new line"
      run(true);
    }
    try {
      run(true);
    } catch (RuntimeException e) {
      run(false);
    }
    finally { // want "starts a new line"
      run(true);
    }
  }
}
"#,
    );
}

#[test]
fn closing_brace_after_code() {
    example(
        "closing-brace-after-code",
        r#"
class Close {
  void run(boolean ready) {
    if (ready) {
      run(false); } // want "follows code"
    if (ready) { run(true); }
  }
}
"#,
    );
}

#[test]
fn redundant_parentheses() {
    let text = r#"
class Parens {
  int run(int a, int b) {
    int c = (a); // want "change nothing"
    if ((a > b)) { // want "change nothing"
      return ((a + b)); // want "change nothing"
    }
    int d = (a + b) * c;
    return (run(a, b)); // want "change nothing"
  }
}
"#;
    example("extra-parentheses", text);
    let (out, applicabilities) = fixes::fixed("extra-parentheses", text);
    assert!(
        out.contains("int c = a;") && out.contains("if (a > b)") && out.contains("return (a + b);"),
        "{out}"
    );
    assert!(applicabilities.iter().all(|a| *a == Unsafe));
}

#[test]
fn inconsistent_indentation() {
    example(
        "inconsistent-indentation",
        r#"
class Indent {
  int size;
   int count; // want "indented differently"
  void run() {
    size = 1;
      count = 2; // want "indented differently"
    if (size > count) {
    size = 0; // want "indented differently"
    }
  }
}
"#,
    );
}

#[test]
fn misleading_indentation() {
    example(
        "misleading-indentation",
        r#"
class Mislead {
  void run(boolean ready, int[] items) {
    if (ready)
      stop();
      start(); // want "indented like the body"
    for (int item : items)
    use(item); // want "not indented deeper"
    if (ready)
      stop();
    start();
    if (ready) stop();
      start();
  }
  void stop() {}
  void start() {}
  void use(int item) {}
}
"#,
    );
}

#[test]
fn slash_run_comment() {
    example_where_comments_matter(
        "slash-run-comment",
        r#"
class Slashes {
  //// switched off for now // want "more slashes"
  int size;
  ////////////////////////
  /// A documentation comment in Markdown.
  int count;
}
"#,
    );
}

#[test]
fn escaped_printable_char() {
    let text = r#"
class Escapes {
  String a = "\u0041BC"; // want "Unicode escape"
  String b = "\u00e9t\u00e9";
  String c = "\\u0041";
  char d = '\u0022';
}
"#;
    example("escaped-printable-char", text);
    let (out, applicabilities) = fixes::fixed("escaped-printable-char", text);
    assert!(out.contains("String a = \"ABC\";"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe]);
}

#[test]
fn invisible_char_in_literal() {
    example(
        "invisible-char-in-literal",
        "class Hidden {\n  String a = \"a\u{a0}b\"; // want \"U+00A0\"\n  String b = \"a\tb\"; // want \"U+0009\"\n  String c = \"a\\tb\";\n  String d = \"caf\u{e9}\";\n}\n",
    );
}

#[test]
fn octal_escape_before_digit() {
    example(
        "octal-escape-ambiguous-end",
        r#"
class Octal {
  String a = "\0123"; // want "runs into the digit"
  String b = "\08"; // want "runs into the digit"
  String c = "\012x";
  String d = "\\08";
}
"#,
    );
}

#[test]
fn long_number_without_separators() {
    example(
        "long-number-without-separators",
        r#"
class Numbers {
  private static final long serialVersionUID = 1234567890123L;
  long a = 10000000L; // want "no underscores"
  int b = 10_000_000;
  int c = 123456;
  double d = 1234567.5; // want "no underscores"
  int e = 0x7FFFFFFF;
}
"#,
    );
}

#[test]
fn irregular_digit_groups() {
    example(
        "irregular-digit-groups",
        r#"
class Groups {
  int a = 1_000_00; // want "different sizes"
  int b = 10_000_000;
  int c = 1000_000; // want "different sizes"
  int d = 0xFFFF_FFFF;
  long e = 0x7FFF_FF_FFFFL; // want "different sizes"
  double f = 1_000.000_1;
}
"#,
    );
}

#[test]
fn default_package() {
    example("packageless-file", "class Loose { // want \"unnamed package\"\n  int size;\n}\n");
    example("packageless-file", "package a;\n\nclass Placed {\n  int size;\n}\n");
}

#[test]
fn missing_license_header() {
    example("missing-license-header", "package a; // want \"no copyright\"\n\nclass A {\n}\n");
    example(
        "missing-license-header",
        "/*\n * Copyright 2024 The Authors.\n */\npackage a;\n\nclass A {\n}\n",
    );
    example("missing-license-header", "// SPDX-License-Identifier: MIT\npackage a;\n\nclass A {\n}\n");
}

#[test]
fn package_path_mismatch() {
    let text = "package com.example.util;\n\nclass Text {\n}\n";
    assert_eq!(
        messages_at("package-path-mismatch", "src/main/java/com/example/util/Text.java", text).len(),
        0
    );
    assert_eq!(messages_at("package-path-mismatch", "com/example/util/Text.java", text).len(), 0);
    assert_eq!(messages_at("package-path-mismatch", "Text.java", text).len(), 0);
    let found = messages_at("package-path-mismatch", "src/main/java/com/example/Text.java", text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("does not match"));
}

#[test]
fn empty_source_file() {
    let pack = pack_with(Vec::new());
    let rule = rule("empty-source-file");
    check_example(
        &pack,
        rule.as_ref(),
        "package a; // want \"declares nothing\"\n\nimport java.util.List;\n",
    );
    check_example(&pack, rule.as_ref(), "package a;\n\nclass A {\n}\n");
    assert!(messages_at("empty-source-file", "a/package-info.java", "/** Docs. */\npackage a;\n").is_empty());
}

#[test]
fn import_kind_order() {
    example(
        "import-kind-order",
        r#"
import java.util.List;
import static java.util.Objects.requireNonNull;
import java.util.Map; // want "second group"
import module java.base; // want "module import"

class Imports {
  List<Map<String, String>> items = requireNonNull(null);
}
"#,
    );
}

#[test]
fn many_static_imports() {
    example(
        "static-import-count",
        r#"
import static java.lang.Math.abs;
import static java.lang.Math.max;
import static java.lang.Math.min;
import static java.lang.Math.sqrt;
import static java.lang.Math.pow; // want "more than 4 static imports"
import static java.lang.Math.floor;

class Statics {
  double v = abs(max(min(1, 2), sqrt(pow(floor(2.5), 2))));
}
"#,
    );
}

#[test]
fn several_top_level_types() {
    let pack = pack_with(Vec::new());
    let rule = rule("several-top-level-types");
    check_example(
        &pack,
        rule.as_ref(),
        "class First {\n}\n\nclass Second { // want \"second top-level type\"\n}\n\ninterface Third { // want \"second top-level type\"\n}\n",
    );
    check_example(&pack, rule.as_ref(), "class Only {\n  class Nested {\n  }\n}\n");
}

#[test]
fn qualified_type_name() {
    let text = r#"
import java.util.List;

class Names {
  java.util.List<String> a; // want "without its package"
  java.lang.String b; // want "without its package"
  java.util.Map<String, String> c;
  java.lang.reflect.Method d;
}
"#;
    example("qualified-type-name", text);
    let (out, applicabilities) = fixes::fixed("qualified-type-name", text);
    assert!(out.contains("  List<String> a;") && out.contains("  String b;"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe, Unsafe]);
}
