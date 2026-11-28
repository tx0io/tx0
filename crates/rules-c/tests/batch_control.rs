//! Rules about switches, jumps, loops and the shape of control flow.

mod common;

use common::{example, example_plain};

#[test]
fn goto_statement() {
    example(
        "goto-statement",
        r#"
int find(const int *items, int n, int wanted)
{
  int i;
  for (i = 0; i < n; i++) {
    if (items[i] == wanted)
      goto found; // want "control jumps to `found` with `goto`"
  }
  return -1;
found:
  return i;
}
"#,
    );
}

#[test]
fn goto_backward() {
    example(
        "goto-backward",
        r#"
int drain(int *queue, int n)
{
  int done = 0;
again:
  if (done < n && queue[done] != 0) {
    done++;
    goto again; // want "this `goto` jumps back to `again`"
  }
  return done;
}
"#,
    );
}

#[test]
fn case_label_in_nested_block() {
    example(
        "case-label-in-nested-block",
        r#"
void copy(char *to, const char *from, int count)
{
  int n = (count + 3) / 4;
  switch (count % 4) {
  case 0:
    do {
      *to++ = *from++;
    case 3: // want "this label jumps into a nested block of the `switch`"
      *to++ = *from++;
    case 2: // want "jumps into a nested block"
      *to++ = *from++;
    case 1: // want "jumps into a nested block"
      *to++ = *from++;
    } while (--n > 0);
  }
}
"#,
    );
}

#[test]
fn switch_on_boolean() {
    example(
        "switch-on-boolean",
        r#"
int speed(int mode)
{
  switch (mode == 2) { // want "this `switch` selects on a value that is 0 or 1"
  case 0:
    return 1;
  case 1:
    return 2;
  }
  switch (mode) {
  case 2:
    return 3;
  }
  return 0;
}
"#,
    );
}

#[test]
fn switch_without_case() {
    example(
        "switch-without-case",
        r#"
int run(int op)
{
  switch (op) { // want "this `switch` has no `case` label"
  default:
    return op;
  }
}
"#,
    );
}

#[test]
fn switch_body_not_block() {
    example(
        "switch-body-not-block",
        r#"
void step(int x, int *count)
{
  switch (x)
    case 1: (*count)++; // want "the body of this `switch` is not a block"
}
"#,
    );
}

#[test]
fn loop_runs_once() {
    example(
        "loop-runs-once",
        r#"
int first_match(const int *items, int n, int wanted)
{
  int found = -1;
  for (int i = 0; i < n; i++) {
    if (items[i] == wanted)
      found = i;
    break; // want "this `break` ends every pass, so the loop runs at most once"
  }
  for (int i = 0; i < n; i++) {
    if (items[i] != wanted)
      continue;
    found = i;
    break;
  }
  return found;
}
"#,
    );
}

#[test]
fn continue_statement() {
    example(
        "continue-statement",
        r#"
int count_positive(const int *items, int n)
{
  int count = 0;
  for (int i = 0; i < n; i++) {
    if (items[i] <= 0)
      continue; // want "this `continue` skips the rest of the loop body"
    count++;
  }
  return count;
}
"#,
    );
}

#[test]
fn loop_with_several_breaks() {
    example(
        "loop-with-several-breaks",
        r#"
int scan(const int *items, int n)
{
  int i;
  for (i = 0; i < n; i++) {
    if (items[i] < 0)
      break;
    if (items[i] == 0)
      break; // want "this loop is left by 2 `break` statements"
  }
  return i;
}
"#,
    );
}

#[test]
fn redundant_continue() {
    example(
        "redundant-continue",
        r#"
int total(const int *items, int n)
{
  int sum = 0;
  for (int i = 0; i < n; i++) {
    sum += items[i];
    continue; // want "this `continue` is the last statement of the loop and does nothing"
  }
  return sum;
}
"#,
    );
}

#[test]
fn redundant_return() {
    example(
        "redundant-return",
        r#"
struct counter { int n; };

void reset(struct counter *c)
{
  c->n = 0;
  return; // want "this `return` is the last statement of the function and does nothing"
}
"#,
    );
}

#[test]
fn boolean_returned_through_if() {
    example(
        "boolean-returned-through-if",
        r#"
#include <stdbool.h>

bool over(int n, int max)
{
  if (n > max) // want "this `if` returns its own condition"
    return true;
  else
    return false;
}

bool under(int n, int min)
{
  if (n < min) { // want "returns its own condition"
    return false;
  }
  return true;
}
"#,
    );
}

#[test]
fn empty_function_body() {
    example_plain(
        "empty-function-body",
        r#"
void on_signal(int s) // want "`on_signal` has an empty body"
{
}

void on_exit_hook(int s)
{
  /* nothing to release */
}
"#,
    );
}

#[test]
fn direct_recursion() {
    example(
        "direct-recursion",
        r#"
unsigned long factorial(unsigned n)
{
  return n < 2 ? 1 : n * factorial(n - 1); // want "`factorial` calls itself"
}
"#,
    );
}

#[test]
fn case_range() {
    example(
        "case-range",
        r#"
int kind(int c)
{
  switch (c) {
  case 'a' ... 'z': // want "this `case` range is an extension of GNU C"
    return 1;
  default:
    return 0;
  }
}
"#,
    );
}

#[test]
fn conditional_without_middle() {
    example(
        "conditional-without-middle",
        r#"
const char *label(const char *name)
{
  return name ?: "none"; // want "`?:` without a middle operand is an extension of GNU C"
}
"#,
    );
}

#[test]
fn statement_expression() {
    example(
        "statement-expression",
        r#"
int square_next(int x)
{
  return ({ int t = x + 1; t * t; }); // want "a statement expression is an extension of GNU C"
}
"#,
    );
}
