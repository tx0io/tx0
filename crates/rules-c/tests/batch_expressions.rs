//! Rules about operators, literals and the style of expressions and statements.

mod common;

use common::{example, example_plain};

#[test]
fn comma_operator() {
    example(
        "comma-operator",
        r#"
int reset(int *a, int *b)
{
  *a = 0, *b = 0; // want "the comma operator joins two expressions here"
  for (int i = 0, j = 1; i < j; i++, j--)
    *a += i;
  return *a;
}
"#,
    );
}

#[test]
fn chained_assignment() {
    example(
        "chained-assignment",
        r#"
void clear(int *low, int *high)
{
  *low = *high = 0; // want "this statement assigns one value to several variables"
}
"#,
    );
}

#[test]
fn assignment_in_argument() {
    example(
        "assignment-in-argument",
        r#"
int next(void);
int process(int n);

int run(void)
{
  int n;
  return process(n = next()); // want "this argument also assigns a variable"
}
"#,
    );
}

#[test]
fn statements_on_one_line() {
    example_plain(
        "statements-on-one-line",
        r#"
void swap(int *a, int *b)
{
  int t = *a; *a = *b; // want "this statement starts on the line of the one before"
  *b = t;
}
"#,
    );
}

#[test]
fn unbraced_body() {
    example(
        "unbraced-body",
        r#"
int clamp(int x)
{
  if (x < 0)
    x = // want "this body has no braces"
      0;
  if (x > 9)
    x = 9;
  for (int i = 0; i < 3; i++) {
    x++;
  }
  return x;
}
"#,
    );
}

#[test]
fn logical_operator_with_constant() {
    example(
        "logical-operator-with-constant",
        r#"
int has_flag(int flags)
{
  if (flags && 0x40) // want "`&&` treats `0x40` as true; `&` was likely meant"
    return 1;
  return flags && 1;
}
"#,
    );
}

#[test]
fn bitwise_operator_on_truth_values() {
    example(
        "bitwise-operator-on-truth-values",
        r#"
int read_byte(void);

int ends_line(const char *buf, int n)
{
  if (n > 0 & read_byte() == '\n') // want "`&` evaluates both truth values; `&&` was likely meant"
    return 1;
  return (n > 0) | (buf[0] == 0);
}
"#,
    );
}

#[test]
fn shift_mixed_with_arithmetic() {
    example(
        "shift-mixed-with-arithmetic",
        r#"
unsigned pack(unsigned hi, unsigned lo)
{
  unsigned a = hi << 8 + lo; // want "`+` and `-` bind tighter than `<<` here"
  unsigned b = (hi << 8) + lo;
  return a + b;
}
"#,
    );
}

#[test]
fn odd_test_on_signed() {
    example(
        "odd-test-on-signed",
        r#"
int count_odd(const int *items, int n)
{
  int count = 0;
  for (int i = 0; i < n; i++) {
    int v = items[i];
    if (v % 2 == 1) // want "for a negative odd `v`, `v % 2` is -1"
      count++;
  }
  unsigned u = (unsigned)n;
  return count + (u % 2 == 1);
}
"#,
    );
}

#[test]
fn neutral_arithmetic() {
    example(
        "neutral-arithmetic",
        r#"
int scaled(int size, int offset)
{
  return size * 1 + offset; // want "`size * 1` leaves the value unchanged"
}
"#,
    );
}

#[test]
fn qualified_return_type() {
    example(
        "qualified-return-type",
        r#"
const int width(void); // want "the qualifier on the return type of `width` has no effect"
const char *name(void);

const int height(void) // want "the qualifier on the return type of `height` has no effect"
{
  return 3;
}
"#,
    );
}

#[test]
fn zero_as_null_pointer() {
    example(
        "zero-as-null-pointer",
        r#"
#include <stddef.h>

int empty(const char *s)
{
  const char *end = 0; // want "`0` stands for a null pointer here; `NULL` says so"
  if (s == 0) // want "`0` stands for a null pointer here"
    return 1;
  return end == NULL;
}
"#,
    );
}

#[test]
fn null_as_integer() {
    example(
        "null-as-integer",
        r#"
#include <stddef.h>

int count(const int *items, int n)
{
  int total = NULL; // want "`NULL` is a pointer constant but stands for an integer here"
  if (n == NULL) // want "stands for an integer here"
    return 0;
  if (items == NULL)
    return 0;
  return total;
}
"#,
    );
}

#[test]
fn void_pointer_arithmetic() {
    example(
        "void-pointer-arithmetic",
        r#"
void *skip_header(void *data)
{
  return data + 16; // want "this arithmetic on a `void *` is an extension of GNU C"
}
"#,
    );
}

#[test]
fn mixed_logical_operators() {
    example(
        "mixed-logical-operators",
        r#"
int ready(int a, int b, int c)
{
  return a || b && c; // want "`&&` and `||` are mixed here without parentheses"
}
"#,
    );
}

#[test]
fn missing_final_newline() {
    let rule = "missing-final-newline";
    let found = common::findings_at(rule, "a.c", "int x;\nint y;");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("the file does not end with a newline"));
    assert!(common::findings_at(rule, "a.c", "int x;\nint y;\n").is_empty());
    assert!(common::findings_at(rule, "a.c", "").is_empty());
}

#[test]
fn trailing_whitespace() {
    let rule = "trailing-whitespace";
    let found = common::findings_at(rule, "a.c", "int x; \nint y;\t\nint z;\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("this line and 1 more end with whitespace"));
    assert!(common::findings_at(rule, "a.c", "int x;\r\nint y;\n").is_empty());
}

#[test]
fn function_count() {
    let rule = "function-count";
    let many = (0..61).fold(String::new(), |out, i| out + &format!("int f{i}(void) {{ return {i}; }}\n"));
    let found = common::findings_at(rule, "a.c", &many);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("this file defines 61 functions, more than 60"));
    let few = (0..60).fold(String::new(), |out, i| out + &format!("int f{i}(void) {{ return {i}; }}\n"));
    assert!(common::findings_at(rule, "a.c", &few).is_empty());
}
