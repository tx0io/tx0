//! The rules about size, complexity and the shape of declarations, macros and comments.

mod common;
mod fixes;

use common::{example, example_as, example_at, example_except, example_max};
use tx0_config::ParamValue;
use tx0_rule::testing::Setup;

#[test]
fn long_function() {
    example_max(
        "long-function",
        4,
        r#"
int grow(int a) // want "`grow` has 6 lines of code, more than 4"
{
  a++;

  /* a note is not code */
  a++;
  a++;
  return a;
}

int calm(int a)
{
  a++;
  return a;
}
"#,
    );
}

#[test]
fn too_many_parameters() {
    example(
        "too-many-parameters",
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
fn deep_nesting() {
    example_max(
        "deep-nesting",
        2,
        r#"
void drain(int a)
{
  while (a)
    if (a > 1)
      for (;;) // want "control statements are nested more than 2 deep here"
        a--;
}

void shallow(int a)
{
  if (a)
    while (a)
      a--;
}
"#,
    );
}

#[test]
fn cyclomatic_complexity() {
    example_max(
        "cyclomatic-complexity",
        4,
        r#"
int branchy(int a, int b) // want "`branchy` has a cyclomatic complexity of 5, more than 4"
{
  if (a && b)
    return 1;
  while (a)
    a--;
  return a ? 2 : 3;
}

int simple(int a)
{
  if (a)
    return 1;
  return 0;
}
"#,
    );
}

#[test]
fn complex_condition() {
    example(
        "complex-condition",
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
fn long_file() {
    // Declarations that a variant adds are lines of code too.
    let params = [("max", ParamValue::Integer(2))];
    example_as(
        "long-file",
        &Setup { path: "a.c", params: &params, ..Setup::default() },
        &["a function after", "a declaration before"],
        r#"int a; // want "the file has 3 lines of code, more than 2"
int b;

/* comments and blank lines are not counted */
int c;
"#,
    );
}

#[test]
fn too_many_returns() {
    example_max(
        "too-many-returns",
        2,
        r#"
int pick(int a) // want "`pick` has 3 return statements, more than 2"
{
  if (a == 1)
    return 1;
  if (a == 2)
    return 2;
  return 0;
}

int one(int a)
{
  if (a)
    return 1;
  return 0;
}
"#,
    );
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
    // The variant that adds a function adds an unused static one, which this rule reports.
    example_except(
        "unused-static-function",
        &["a function after"],
        r#"
static int helper(void) { // want "the static function `helper` is never used"
  return 1;
}

static int used(void)
{
  return 2;
}

int api(void)
{
  return used();
}
"#,
    );
}

#[test]
fn unused_variable() {
    example(
        "unused-variable",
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
fn old_style_definition() {
    example(
        "old-style-definition",
        r#"
int add(a, b) // want "`add` is defined in the old style without a prototype"
  int a, b;
{
  return a + b;
}

int sub(int a, int b)
{
  return a - b;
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
    // The finding is at the first declaration, which a declaration put before replaces.
    example_as(
        "missing-include-guard",
        &Setup { path: "a.h", ..Setup::default() },
        &["a declaration before"],
        r#"int f(void); // want "include guard"
int g(void);
"#,
    );
    let guarded = "#ifndef A_H\n#define A_H\nint f(void);\n#endif\n";
    let pragma = "#pragma once\nint f(void);\n";
    example_at("missing-include-guard", "a.h", guarded);
    example_at("missing-include-guard", "a.h", pragma);
    example_at("missing-include-guard", "a.c", "int f(void);\n");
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
