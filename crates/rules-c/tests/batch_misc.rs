//! Rules about macros as functions, numbers, extensions, exits and integer conversions.

mod common;

use common::{example, example_plain};

#[test]
fn function_like_macro() {
    example_plain(
        "function-like-macro",
        r#"
#define SQUARE(x) ((x) * (x)) // want "`SQUARE` could be a function"
#define FIELD(s, f) ((s).f)
#define STR(x) #x
"#,
    );
}

#[test]
fn magic_number() {
    example(
        "magic-number",
        r#"
int fits(int len)
{
  int limit = 1500;
  return len > 1472 && len < limit; // want "`1472` is a number without a name"
}
"#,
    );
}

#[test]
fn nested_switch() {
    example(
        "nested-switch",
        r#"
int classify(int kind, int sub)
{
  switch (kind) {
  case 1:
    switch (sub) { // want "this `switch` is nested in another `switch`"
    case 0:
      return 10;
    default:
      return 11;
    }
  default:
    return 0;
  }
}
"#,
    );
}

#[test]
fn for_without_init_or_step() {
    example(
        "for-without-init-or-step",
        r#"
int drain(int n)
{
  int steps = 0;
  for (; n > 0;) { // want "this `for` has only a condition; `while` says the same"
    n /= 2;
    steps++;
  }
  for (;;)
    return steps;
}
"#,
    );
}

#[test]
fn build_time_macro() {
    example(
        "build-time-macro",
        r#"
const char *built = __DATE__; // want "`__DATE__` makes every build different"
"#,
    );
}

#[test]
fn inline_assembly() {
    example(
        "inline-assembly",
        r#"
void barrier(void)
{
  __asm__ volatile("" ::: "memory"); // want "this code is written in assembly"
}
"#,
    );
}

#[test]
fn confusable_name() {
    example(
        "confusable-name",
        r#"
int sum(int n)
{
  int l = 0; // want "the name `l` reads like a digit"
  for (int i = 0; i < n; i++)
    l += i;
  return l;
}
"#,
    );
}

#[test]
fn exit_status_out_of_range() {
    example(
        "exit-status-out-of-range",
        r#"
#include <stdlib.h>

int main(int argc, char **argv)
{
  if (argc < 2)
    exit(-1); // want "the exit status -1 arrives as 255"
  return argv[1][0] == 'x' ? 0 : 1;
}
"#,
    );
}

#[test]
fn ignored_error_result() {
    example(
        "ignored-error-result",
        r#"
#include <unistd.h>

void enter(const char *dir)
{
  chdir(dir); // want "`chdir` can fail, and its result is ignored"
}
"#,
    );
}

#[test]
fn overflow_check_relies_on_wrap() {
    example(
        "overflow-check-relies-on-wrap",
        r#"
int fits(int len, int n)
{
  if (len + n < len) // want "this test relies on signed arithmetic on `len` wrapping, which is undefined"
    return 0;
  unsigned u = (unsigned)len;
  return u + 1u < u;
}
"#,
    );
}

#[test]
fn narrow_loop_counter() {
    example(
        "narrow-loop-counter",
        r#"
void clear(char *buf, int n)
{
  for (unsigned char i = 0; i < n; i++) // want "`i` has 8 bits and may wrap before it reaches `n`"
    buf[i] = 0;
}
"#,
    );
}

#[test]
fn signed_unsigned_comparison() {
    example(
        "signed-unsigned-comparison",
        r#"
#include <stddef.h>

int below(int i, size_t count, unsigned char small)
{
  if (i < small)
    return 2;
  return i < count; // want "the signed `i` is compared as unsigned with `count`"
}
"#,
    );
}

#[test]
fn signed_unsigned_comparison_of_counters_from_zero() {
    example(
        "signed-unsigned-comparison",
        r#"
#include <stddef.h>

int sum(const int *a, size_t count, int start)
{
  int total = 0, j;
  for (int i = 0; i < count; i++)
    total += a[i];
  for (j = 1; j < count && total > 0; ++j)
    total -= a[j];
  for (int k = start; k < count; k++) // want "the signed `k` is compared as unsigned with `count`"
    total += a[k];
  for (int m = 0; m < count; m++) { // want "the signed `m` is compared as unsigned with `count`"
    m -= 2;
    total += a[0];
  }
  for (int n = 0; n < count; n--) // want "the signed `n` is compared as unsigned with `count`"
    total++;
  return total;
}
"#,
    );
}

#[test]
fn block_address_escapes() {
    example(
        "block-address-escapes",
        r#"
#include <string.h>

size_t label_length(int n)
{
  const char *p = "none";
  if (n > 0) {
    char tmp[16];
    tmp[0] = 'a';
    tmp[1] = 0;
    p = tmp; // want "`p` points to `tmp`, whose block ends before `p` is used again"
  }
  return strlen(p);
}
"#,
    );
}

#[test]
fn empty_struct() {
    example(
        "empty-struct",
        r#"
struct marker {}; // want "a struct without members is an extension of GNU C"
"#,
    );
}

#[test]
fn const_value_parameter_in_declaration() {
    example(
        "const-value-parameter-in-declaration",
        r#"
int area(const int w, int h); // want "`const` on a parameter passed by value means nothing in a declaration"
int length(const char *s);
"#,
    );
}

#[test]
fn diagnostic_pragma_not_restored() {
    let rule = "diagnostic-pragma-not-restored";
    let off = "#pragma GCC diagnostic ignored \"-Wsign-compare\"\nint f(void);\n";
    let found = common::findings_at(rule, "quiet.h", off);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("this warning stays off for every file that includes the header"));
    let scoped = "#pragma GCC diagnostic push\n#pragma GCC diagnostic ignored \"-Wsign-compare\"\nint f(void);\n#pragma GCC diagnostic pop\n";
    assert!(common::findings_at(rule, "quiet.h", scoped).is_empty());
    assert!(common::findings_at(rule, "quiet.c", off).is_empty());
}
