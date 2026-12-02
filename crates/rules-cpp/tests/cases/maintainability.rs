//! The rules about size, complexity and the shape of declarations, macros and comments.

use super::common;
use super::fixes;

use common::example;
use tx0_config::{Effective, Level, ParamValue};
use tx0_cpp_rules::{pack_with, rules};
use tx0_diagnostics::suppress::Date;

/// The findings of a rule with one integer parameter set.
fn with_max(name: &str, max: i64, text: &str) -> Vec<String> {
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/cpp:{name}")).expect("rule exists");
    let effective = Effective {
        rule: rule.info().id.clone(),
        level: Level::Warning,
        params: [("max".to_owned(), ParamValue::Integer(max))].into_iter().collect(),
        because: Vec::new(),
    };
    let report = tx0_rule::check_file(
        &pack_with(Vec::new()),
        &[(rule.as_ref(), &effective)],
        "a.c",
        text,
        Date { year: 2026, month: 1, day: 1 },
    );
    report.findings.into_iter().map(|f| f.message).collect()
}

#[test]
fn function_length() {
    let text = "int f(int a)\n{\n  a++;\n\n  /* note */\n  a++;\n  return a;\n}\n";
    assert_eq!(with_max("function-length", 5, text), ["`f` has 5 lines of code, more than 5"; 0]);
    assert_eq!(with_max("function-length", 4, text), ["`f` has 5 lines of code, more than 4"]);
}

#[test]
fn parameter_count() {
    example(
        "parameter-count",
        r#"
int many(int a, int b, int c, int d, int e, int f, int g, int h) // want "`many` takes 8 parameters, more than 7"
{
  return a + b + c + d + e + f + g + h;
}

int few(int a, int b)
{
  return a + b;
}
"#,
    );
}

#[test]
fn nesting_depth() {
    let text = "void f(int a)\n{\n  if (a)\n    while (a)\n      for (;;)\n        if (a > 1)\n          a--;\n        else if (a)\n          break;\n}\n";
    assert_eq!(with_max("nesting-depth", 4, text), Vec::<String>::new());
    assert_eq!(with_max("nesting-depth", 3, text), ["control statements are nested more than 3 deep here"]);
}

#[test]
fn cyclomatic_complexity() {
    let text = "int f(int a, int b)\n{\n  if (a && b)\n    return 1;\n  while (a)\n    a--;\n  return a ? 2 : 3;\n}\n";
    assert_eq!(with_max("cyclomatic-complexity", 5, text), Vec::<String>::new());
    assert_eq!(
        with_max("cyclomatic-complexity", 4, text),
        ["`f` has a cyclomatic complexity of 5, more than 4"]
    );
}

#[test]
fn boolean_expression_complexity() {
    example(
        "boolean-expression-complexity",
        r#"
int check(int a, int b, int c, int d, int e, int f)
{
  if (a && b || (c && !(d || e)) || f) // want "this condition joins 5 `&&` and `||` operators, more than 4"
    return 1;
  return a && b && c && d;
}
"#,
    );
}

#[test]
fn file_length() {
    let text = "int a;\nint b;\n\nint c;\n";
    assert_eq!(with_max("file-length", 3, text), Vec::<String>::new());
    assert_eq!(with_max("file-length", 2, text), ["the file has 3 lines of code, more than 2"]);
}

#[test]
fn return_count() {
    let text =
        "int f(int a)\n{\n  if (a == 1)\n    return 1;\n  if (a == 2)\n    return 2;\n  return 0;\n}\n";
    assert_eq!(with_max("return-count", 3, text), Vec::<String>::new());
    assert_eq!(with_max("return-count", 2, text), ["`f` has 3 return statements, more than 2"]);
}

#[test]
fn todo_comment() {
    example(
        "todo-comment",
        r#"
int f(int a)
{
  /* TODO handle negative values */ return a; // want "marks work left to do"
}

/* The todo list is kept elsewhere. */
"#,
    );
}

#[test]
fn commented_out_code() {
    example(
        "commented-out-code",
        r#"
int f(int a)
{
  /* a = recount(a); */ return a; // want "this comment holds code"
}

/* Returns the count; never negative. */
int g(void);
"#,
    );
}

#[test]
fn unused_static_function() {
    let text = "static int helper(void)\n{\n  return 1;\n}\n\nstatic int used(void)\n{\n  return 2;\n}\n\nint api(void)\n{\n  return used();\n}\n";
    let rule =
        rules().into_iter().find(|r| r.info().id == "tx0/cpp:unused-static-function").expect("rule exists");
    let effective = Effective {
        rule: rule.info().id.clone(),
        level: Level::Warning,
        params: std::collections::BTreeMap::default(),
        because: Vec::new(),
    };
    let report = tx0_rule::check_file(
        &pack_with(Vec::new()),
        &[(rule.as_ref(), &effective)],
        "a.c",
        text,
        Date { year: 2026, month: 1, day: 1 },
    );
    let messages: Vec<_> = report.findings.into_iter().map(|f| f.message).collect();
    assert_eq!(messages, ["the static function `helper` is never used"]);
}

#[test]
fn unused_local_variable() {
    example(
        "unused-local-variable",
        r#"
int f(int a)
{
  int spare; // want "`spare` is never used"
  int used = a;
  int maybe = 0;
#if 0
  maybe = 1;
#endif
  return used;
}
"#,
    );
}

#[test]
fn shadowed_variable() {
    example(
        "shadowed-variable",
        r#"
int f(int n)
{
  int i = 0;
  int total = 0;
  for (int k = 0; k < n; k++) {
    int i = k; // want "`i` hides a variable of the same name declared around it"
    int n = i; // want "`n` hides a variable of the same name declared around it"
    total += n;
  }
  return total + i;
}
"#,
    );
}

#[test]
fn register_storage() {
    example(
        "register-storage",
        r#"
int f(int n)
{
  register int i = n; // want "`register` has no effect but to forbid taking the address"
  return i;
}
"#,
    );
}

#[test]
fn stray_semicolon() {
    example(
        "stray-semicolon",
        r#"
int f(int n)
{
  n++;; // want "this semicolon is an empty statement"
  for (;;)
    ;
  return n;
}
"#,
    );
}

#[test]
fn stray_semicolon_fix() {
    use tx0_diagnostics::Applicability::Unsafe;
    let (out, applicabilities) = fixes::fixed("stray-semicolon", "void f(int n)\n{\n  n++;;\n}\n");
    assert_eq!(out, "void f(int n)\n{\n  n++;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn macro_body_unparenthesized() {
    example(
        "macro-body-unparenthesized",
        r#"
#define HEADER 8
#define SIZE HEADER + 16 // want "the body of `SIZE` is not in parentheses"
#define WRAPPED (HEADER + 16)
#define NEGATIVE -1
#define CALLED f(1) + 2
"#,
    );
}

#[test]
fn macro_parameter_unparenthesized() {
    example(
        "macro-parameter-unparenthesized",
        r#"
#define SQUARE(x) x * x // want "`x` is used without parentheses in the body of `SQUARE`"
#define SAFE(x) ((x) * (x))
#define STMT(x) do { x = 1; } while (0)
#define CALL(x) f(x)
"#,
    );
}

#[test]
fn missing_include_guard() {
    let rule =
        rules().into_iter().find(|r| r.info().id == "tx0/cpp:missing-include-guard").expect("rule exists");
    let effective = Effective {
        rule: rule.info().id.clone(),
        level: Level::Warning,
        params: std::collections::BTreeMap::default(),
        because: Vec::new(),
    };
    let run = |path: &str, text: &str| {
        tx0_rule::check_file(
            &pack_with(Vec::new()),
            &[(rule.as_ref(), &effective)],
            path,
            text,
            Date { year: 2026, month: 1, day: 1 },
        )
        .findings
        .len()
    };
    assert_eq!(run("a.h", "int f(void);\n"), 1);
    assert_eq!(run("a.h", "#ifndef A_H\n#define A_H\nint f(void);\n#endif\n"), 0);
    assert_eq!(run("a.h", "#pragma once\nint f(void);\n"), 0);
    assert_eq!(run("a.c", "int f(void);\n"), 0);
}

#[test]
fn string_literal_pointer() {
    example(
        "string-literal-pointer",
        r#"
char *name = "default"; // want "a pointer to non-const `char` points to a string literal"
const char *kept = "default";
char copy[] = "default";
"#,
    );
}

#[test]
fn mixed_declarators() {
    example(
        "mixed-declarators",
        r#"
int* a, b; // want "this declaration declares pointers and non-pointers together"
int *c, *d;
int e, f;
"#,
    );
}

#[test]
fn setjmp_longjmp() {
    example(
        "setjmp-longjmp",
        r#"
#include <setjmp.h>

static jmp_buf env;

void fail(void)
{
  longjmp(env, 1); // want "`longjmp` transfers control past the functions in between"
}
"#,
    );
}

#[test]
fn lambda_length() {
    let text = "void f() {\n  auto g = [] {\n    int a = 1;\n    a++;\n    return a;\n  };\n  (void)g;\n}\n";
    assert_eq!(with_max("lambda-length", 3, text), ["the lambda spans 5 lines, more than 3"]);
    assert!(with_max("lambda-length", 5, text).is_empty());
}

#[test]
fn class_member_count() {
    let text = "class A {\n public:\n  void a();\n  void b();\n  int c() const { return 0; }\n  int x;\n};\n";
    assert_eq!(
        with_max("class-member-count", 2, text),
        ["the class declares 3 member functions, more than 2"]
    );
    assert!(with_max("class-member-count", 3, text).is_empty());
}
