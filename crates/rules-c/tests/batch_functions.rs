//! Rules about loops, variable arguments, GNU extensions, headers and casts.

mod common;

use common::example;

#[test]
fn loop_condition_never_changes() {
    example(
        "loop-condition-never-changes",
        r#"
int drain(int left, int step)
{
  int total = 0;
  while (left > 0) // want "nothing in the loop changes what this condition tests"
    total += step;
  while (step > 0)
    step--;
  return total;
}
"#,
    );
}

#[test]
fn nested_function() {
    example(
        "nested-function",
        r#"
int outer(int x)
{
  int inner(int y) { return y + x; } // want "`inner` is defined inside another function"
  return inner(1);
}
"#,
    );
}

#[test]
fn label_address() {
    example(
        "label-address",
        r#"
int run(int op)
{
  void *next = &&done; // want "taking the address of a label is an extension of GNU C"
  if (op)
    goto *next;
done:
  return op;
}
"#,
    );
}

#[test]
fn range_designator() {
    example(
        "range-designator",
        r#"
int table[16] = { [0 ... 15] = -1 }; // want "a range designator is an extension of GNU C"
"#,
    );
}

#[test]
fn obsolete_header() {
    example(
        "obsolete-header",
        r#"
#include <varargs.h> // want "<varargs.h> is obsolete; use <stdarg.h>"
#include <stdio.h>
"#,
    );
}

#[test]
fn va_arg_promoted_type() {
    example(
        "va-arg-promoted-type",
        r#"
#include <stdarg.h>

int first_char(int n, ...)
{
  va_list ap;
  va_start(ap, n);
  int c = va_arg(ap, char); // want "`char` arrives promoted to `int`, so `va_arg` cannot read it"
  int d = va_arg(ap, int);
  va_end(ap);
  return c + d;
}
"#,
    );
}

#[test]
fn va_start_without_end() {
    example(
        "va-start-without-end",
        r#"
#include <stdarg.h>

int sum(int n, ...)
{
  va_list ap;
  va_start(ap, n); // want "`va_start` has no `va_end` in this function"
  int total = 0;
  for (int i = 0; i < n; i++)
    total += va_arg(ap, int);
  return total;
}
"#,
    );
}

#[test]
fn va_start_not_last_parameter() {
    example(
        "va-start-not-last-parameter",
        r#"
#include <stdarg.h>

int logf(int level, const char *fmt, ...)
{
  va_list ap;
  va_start(ap, level); // want "`va_start` is given `level`, but the last named parameter is `fmt`"
  int n = va_arg(ap, int);
  va_end(ap);
  return n + level + (fmt != 0);
}
"#,
    );
}

#[test]
fn identical_case_bodies() {
    example(
        "identical-case-bodies",
        r#"
int code(int kind, int *out)
{
  switch (kind) {
  case 1:
    *out = 10;
    return 1;
  case 2:
    *out = 20;
    return 2;
  case 3:
    *out = 10; // want "this clause runs the same statements as an earlier one"
    return 1;
  default:
    return 0;
  }
}
"#,
    );
}

#[test]
fn integer_cast_to_pointer() {
    example(
        "integer-cast-to-pointer",
        r#"
char *device(void)
{
  return (char *)0x40001000; // want "an integer is cast to a pointer"
}
"#,
    );
}

#[test]
fn negative_to_unsigned() {
    example(
        "negative-to-unsigned",
        r#"
unsigned all_bits(void)
{
  unsigned mask = -1; // want "`-1` is stored in an unsigned variable as its largest values"
  return mask;
}
"#,
    );
}
