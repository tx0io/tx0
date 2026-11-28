mod common;

use std::fmt::Write as _;

use common::{example, example_where_lines_matter, rule};
use tx0_config::{Effective, Level, ParamValue};
use tx0_diagnostics::suppress::Date;
use tx0_kotlin_rules::pack_with;
use tx0_rule::check_file;

/// The messages of a rule's findings with one integer parameter set.
fn findings_with(name: &str, param: &str, value: i64, text: &str) -> Vec<String> {
    let rule = rule(name);
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: Level::Warning,
        params: [(param.to_owned(), ParamValue::Integer(value))].into_iter().collect(),
        because: Vec::new(),
    };
    let report = check_file(
        &pack_with(Vec::new()),
        &[(rule.as_ref(), &effective)],
        "example.kt",
        text,
        Date { year: 2026, month: 1, day: 1 },
    );
    report.findings.into_iter().map(|f| f.message).collect()
}

#[test]
fn long_function() {
    let mut body = String::new();
    for i in 0..61 {
        let _ = writeln!(body, "    println({i})");
    }
    let text = format!(
        "fun long() {{ // want \"`long` has 63 lines of code, more than 60\"\n{body}}}\n\nfun short() {{\n    println(1)\n}}\n"
    );
    example_where_lines_matter("long-function", &text);
    assert_eq!(findings_with("long-function", "max", 100, &text).len(), 0);
}

#[test]
fn too_many_parameters() {
    example(
        "parameter-count-limit",
        r#"
fun wide(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int, h: Int) = a // want "`wide` has 8 parameters, more than 7"
fun narrow(a: Int, b: Int) = a
class Wide(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int, h: Int) // want "the constructor of `Wide` has 8 parameters"
data class Record(val a: Int, val b: Int, val c: Int, val d: Int, val e: Int, val f: Int, val g: Int, val h: Int)
"#,
    );
    assert_eq!(findings_with("parameter-count-limit", "max", 1, "fun f(a: Int, b: Int) = a\n").len(), 1);
}

#[test]
fn deep_nesting() {
    example(
        "deep-nesting",
        r#"
fun deep(items: List<List<Int>>) {
    for (row in items) {
        for (x in row) {
            if (x > 0) {
                while (x > 10) {
                    if (x == 11) { // want "this is nested 5 levels deep, more than 4"
                        println(x)
                    }
                }
            }
        }
    }
}

fun chain(x: Int) {
    if (x == 1) {
    } else if (x == 2) {
    } else if (x == 3) {
    } else if (x == 4) {
    } else if (x == 5) {
    }
}
"#,
    );
}

#[test]
fn cyclomatic_complexity() {
    let mut body = String::new();
    for i in 0..15 {
        let _ = writeln!(body, "    if (x == {i}) println({i})");
    }
    let text = format!(
        "fun branches(x: Int) {{ // want \"`branches` has a cyclomatic complexity of 16, more than 15\"\n{body}}}\n\nfun simple(x: Int) = if (x > 0) 1 else 0\n"
    );
    example("cyclomatic-complexity", &text);
    assert_eq!(
        findings_with("cyclomatic-complexity", "max", 1, "fun f(x: Int) = if (x > 0 && x < 9) 1 else 0\n")
            .len(),
        1
    );
}

#[test]
fn complex_boolean_expression() {
    example(
        "complex-boolean-expression",
        r#"
fun valid(a: Boolean, b: Boolean, c: Boolean, d: Boolean, e: Boolean, f: Boolean): Boolean {
    if (a && b || c && d || e && f) return true // want "the condition has 5 `&&` and `||` operators, more than 4"
    return a && (b || c)
}
"#,
    );
}

#[test]
fn long_file() {
    let text = "val a = 1\nval b = 2\nval c = 3\n";
    let messages = findings_with("long-file", "max", 2, text);
    assert_eq!(messages, ["the file has 3 lines of code, more than 2"]);
    assert!(findings_with("long-file", "max", 3, text).is_empty());
}

#[test]
fn too_many_returns() {
    example(
        "too-many-returns",
        r#"
fun exits(x: Int): Int { // want "`exits` has 6 `return` statements, more than 5"
    if (x == 1) return 1
    if (x == 2) return 2
    if (x == 3) return 3
    if (x == 4) return 4
    if (x == 5) return 5
    listOf(1).forEach { return@forEach }
    return 0
}

fun few(x: Int): Int {
    if (x == 1) return 1
    return 0
}
"#,
    );
}

#[test]
fn too_many_functions() {
    let text = "class Small {\n    fun a() = 1\n    fun b() = 2\n}\n";
    assert_eq!(
        findings_with("too-many-functions", "max", 1, text),
        ["this declares 2 functions, more than 1"]
    );
    assert!(findings_with("too-many-functions", "max", 2, text).is_empty());
}

#[test]
fn cognitive_complexity() {
    example(
        "nesting-weighted-complexity",
        r#"
fun tangled(items: List<Int>, flag: Boolean, other: Boolean): Int { // want "`tangled` has a cognitive complexity of 18, more than 15"
    var total = 0
    for (item in items) {
        if (item > 0) {
            if (flag && other || item > 10) {
                when (item) {
                    1 -> total++
                    else -> {
                        while (total < item) {
                            total += 1
                        }
                    }
                }
            } else if (other) {
                total--
            }
        }
    }
    return total
}

fun flat(a: Int): Int {
    if (a > 0) return 1
    if (a < 0) return -1
    return 0
}
"#,
    );
}

#[test]
fn long_lambda() {
    let body = "        work(1)\n".repeat(41);
    let text = format!("fun run() {{\n    repeat(3) {{\n{body}    }}\n}}\n");
    let short = "        work(1)\n".repeat(5);
    let fine = format!("fun run() {{\n    repeat(3) {{\n{short}    }}\n}}\n");
    let rule = rule("long-lambda");
    let pack = pack_with(Vec::new());
    let long = tx0_rule::testing::run(&pack, rule.as_ref(), &text);
    assert_eq!(long.findings.len(), 1);
    assert!(
        long.findings[0].message.contains("43 lines of code, more than 40"),
        "{}",
        long.findings[0].message
    );
    assert!(tx0_rule::testing::run(&pack, rule.as_ref(), &fine).findings.is_empty());
}

#[test]
fn long_line() {
    let long = format!("val text = \"{}\"\n", "x".repeat(130));
    let rule = rule("long-line");
    let pack = pack_with(Vec::new());
    let report = tx0_rule::testing::run(&pack, rule.as_ref(), &long);
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].message.contains("143 characters, more than 120"));
    let url = format!("val link = \"https://example.com/{}\"\n", "x".repeat(130));
    assert!(tx0_rule::testing::run(&pack, rule.as_ref(), &url).findings.is_empty());
    let import = format!("import org.example.{}\n", "x".repeat(130));
    assert!(tx0_rule::testing::run(&pack, rule.as_ref(), &import).findings.is_empty());
}
