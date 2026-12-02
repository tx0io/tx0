//! The rules about control flow, conditions and the shape of statements.

use super::common;
use super::fixes;

use common::example;

#[test]
fn local_address_in_global() {
    example(
        "local-address-in-global",
        r#"
int *current;
int saved;

void run(void)
{
  int frame = 0;
  static int kept;
  current = &frame; // want "the global `current` keeps the address of the local `frame`"
  current = &kept;
  current = &saved;
}
"#,
    );
}

#[test]
fn uninitialized_read() {
    example(
        "uninitialized-read",
        r#"
int f(int);

int sum(int k)
{
  int n;
  int m;
  int total = 0;
  const int braced{k};
  total += braced;
  total += n; // want "`n` is read before a value is assigned to it"
  m = k;
  total += m;
  return total;
}

int later(int k)
{
  int x;
  if (k)
    x = 1;
  else
    x = 2;
  return x;
}

int included(unsigned op)
{
  unsigned eq;
  switch (op) {
    default: return -1;
#define OP(name, value) case name: eq = value; break;
#include "ops.def"
  }
  return eq;
}

int returned(void)
{
  int r;
  return f(r); // want "`r` is read before a value is assigned to it"
}

void address(int *p);

int through_pointer(void)
{
  int v;
  address(&v);
  return v;
}
"#,
    );
}

#[test]
fn void_main() {
    example(
        "void-main",
        r#"
void main(void) // want "`main` is defined to return `void`"
{
}
"#,
    );
}

#[test]
fn unreachable_code() {
    example(
        "unreachable-code",
        r#"
#include <stdlib.h>

void cleanup(int *p);

int run(int *p, int n)
{
  switch (n) {
  case 1:
    return 1;
    cleanup(p); // want "this statement is never reached"
  case 2:
    break;
  }
  if (n > 3) {
    exit(1);
    n++; // want "this statement is never reached"
  }
  if (n > 4) {
    throw std::invalid_argument("n");
    cleanup(p); // want "this statement is never reached"
  }
  if (n > 2)
    goto out;
  return 0;
  n = 5; // want "this statement is never reached"
out:
  cleanup(p);
  return n;
}
"#,
    );
}

#[test]
fn empty_loop_body() {
    example(
        "empty-loop-body",
        r#"
int busy(void);

int count(int n)
{
  int total = 0;
  while (n--); // want "this semicolon is the whole body of the loop"
  {
    total += n;
  }
  for (n = 0; n < 4; n++); // want "this semicolon is the whole body of the loop"
    total++;
  while (busy());
  return total;
}

int mixed(int n)
{
  int total = 0;
  while (busy());
			total += n;
  return total;
}
"#,
    );
}

#[test]
fn comma_in_condition() {
    example(
        "comma-in-condition",
        r#"
int test(int a, int b)
{
  if (a, b) // want "only the last part of this comma expression decides the condition"
    return 1;
  while ((a = b, a > 0))
    b--;
  return 0;
}
"#,
    );
}

#[test]
fn expression_without_effect() {
    example(
        "expression-without-effect",
        r#"
int f(void);

void stmts(int x, volatile int *reg)
{
  x == 0; // want "the value of this expression is not used"
  x + 1; // want "the value of this expression is not used"
  *reg;
  f() == 0;
  x = 1;
  (void)x;
}
"#,
    );
}

#[test]
fn impossible_condition() {
    example(
        "impossible-condition",
        r#"
int range(int x, int y)
{
  if (x < 0 && x > 10) // want "this condition is always false"
    return 1;
  if (x > 5 || x < 10) // want "this condition is always true"
    return 2;
  if (x == 1 && x == 2) // want "this condition is always false"
    return 3;
  if (x != 1 || x != 2) // want "this condition is always true"
    return 4;
  if (x > 0 && x < 10)
    return 5;
  if (x < 0 || x > 10)
    return 6;
  if (x < 0 && y > 10)
    return 7;
  return 0;
}
"#,
    );
}

#[test]
fn goto_into_block() {
    example(
        "goto-into-block",
        r#"
int run(int n)
{
  if (n)
    goto inside; // want "`goto inside` jumps into a block past the initialization of its variables"
  {
    int k = n * 2;
inside:
    n += k;
  }
  if (n > 1)
    goto out;
  n++;
out:
  return n;
}
"#,
    );
}

#[test]
fn unused_label() {
    example(
        "unused-label",
        r#"
int run(int n)
{
  if (n)
    goto out;
  n++;
spare: // want "the label `spare` is never used"
  n--;
out:
  return n;
}
"#,
    );
}

#[test]
fn duplicate_include() {
    example(
        "duplicate-include",
        r#"
#include <stdio.h>
#include "list.h"
#include <stdio.h> // want "<stdio.h> is already included above"
#define ITEM(x) x,
#include "items.h"
#undef ITEM
#define ITEM(x) #x,
#include "items.h"
#ifdef EXTRA
#include "list.h"
#endif
"#,
    );
}

#[test]
fn duplicate_include_fix() {
    use tx0_diagnostics::Applicability::Unsafe;
    let (out, applicabilities) =
        fixes::fixed("duplicate-include", "#include <a.h>\n#include <b.h>\n#include <a.h>\nint x;\n");
    assert_eq!(out, "#include <a.h>\n#include <b.h>\nint x;\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn switch_without_default() {
    example(
        "switch-without-default",
        r#"
int pick(int n)
{
  switch (n) { // want "this `switch` has no `default` case"
  case 1:
    return 1;
  }
  switch (n) {
  case 1:
    return 1;
  default:
    return 0;
  }
}

enum class Kind { text, number };
int size(Kind k)
{
  switch (k) {
  case Kind::text:
    return 1;
  case Kind::number:
    return 2;
  }
  switch (k) { // want "this `switch` has no `default` case"
  case Kind::text:
    return 1;
  }
  switch (static_cast<Align>(k)) {
  case Align::left:
    return 3;
  }
  return 0;
}
"#,
    );
}

#[test]
fn default_not_last() {
    example(
        "default-not-last",
        r#"
int pick(int n)
{
  switch (n) {
  default: // want "`default` is not the last case of the `switch`"
    return 0;
  case 1:
    return 1;
  }
}
"#,
    );
}

#[test]
fn nested_conditional() {
    example(
        "nested-conditional",
        r#"
int sign(int n)
{
  return n > 0 ? 1 : n < 0 ? -1 : 0; // want "a conditional expression is nested in another one"
}
"#,
    );
}

#[test]
fn empty_block() {
    example(
        "empty-block",
        r#"
void run(int err)
{
  if (err) {} // want "this block is empty"
  if (err > 1) {
    /* nothing to undo */
  }
}
"#,
    );
}

#[test]
fn collapsible_if() {
    example(
        "collapsible-if",
        r#"
int both(int a, int b)
{
  if (a) {
    if (b) // want "this `if` can be joined with the one around it"
      return 1;
  }
  if (a) {
    if (b)
      return 2;
    else
      return 3;
  }
  return 0;
}

template <typename T> int sized(T t)
{
  if constexpr (sizeof(T) > 4) {
    if (t.big())
      return 1;
  }
  return 0;
}
"#,
    );
}

#[test]
fn else_after_jump() {
    example(
        "else-after-jump",
        r#"
int check(int err)
{
  if (err)
    return err;
  else { // want "this `else` follows a branch that always leaves"
    err = 1;
  }
  if (err > 1)
    err = 2;
  else
    err = 3;
  return err;
}

template <typename T> int text(T s)
{
  if constexpr (sizeof(T) == 0) {
    return 0;
  } else {
    return s.size();
  }
}
"#,
    );
}

#[test]
fn constant_if_condition() {
    example(
        "constant-if-condition",
        r#"
int run(int n)
{
  if (0) // want "the condition is a constant"
    n++;
  if (n)
    n--;
  return n;
}
"#,
    );
}

#[test]
fn boolean_literal_comparison() {
    example(
        "boolean-literal-comparison",
        r#"
#include <stdbool.h>

int check(bool done, int n)
{
  if (done == true) // want "a value is compared with a boolean literal"
    return 1;
  return n == 1;
}
"#,
    );
}

#[test]
fn redundant_boolean_conditional() {
    example(
        "redundant-boolean-conditional",
        r#"
#include <stdbool.h>

bool check(int n)
{
  bool a = n > 0 ? true : false; // want "this conditional chooses between `true` and `false`; the condition itself"
  return n ? false : true; // want "the negated condition says the same"
}
"#,
    );
}

#[test]
fn loop_counter_assigned() {
    example(
        "loop-counter-assigned",
        r#"
void skip(int *a, int n)
{
  int i;
  for (i = 0; i < n; i++) {
    if (a[i] == 0)
      i++; // want "the loop counter `i` is changed in the body as well"
  }
  for (i = 0; i < n; i++)
    a[i] = 0;
}
"#,
    );
}

#[test]
fn misleading_indentation() {
    example(
        "misleading-indentation",
        r#"
void log_error(int err);

int check(int err)
{
  if (err)
    log_error(err);
    return err; // want "this statement is indented as if it were in the body above"
}

int fine(int err)
{
  if (err)
    log_error(err);
  return err;
}
"#,
    );
}
