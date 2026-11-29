//! Rules about expressions, loops and comments that do not do what they appear to.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability;

#[test]
fn sizeof_side_effect() {
    example(
        "sizeof-side-effect",
        r#"
int next(int *items, int i, int n)
{
  int size = sizeof(items[i++]); // want "this change inside `sizeof` never happens"
  int other = sizeof(n = 4); // want "never happens"
  return size + other + (int)sizeof(int) + (int)sizeof(items[i]) + (int)sizeof(next(items, i, n));
}
"#,
    );
}

#[test]
fn pointer_to_narrow_integer() {
    example(
        "pointer-to-narrow-integer",
        r#"
#include <stdint.h>

unsigned hash(char *p, char buf[8], int n)
{
  unsigned h = (unsigned)p; // want "a pointer is cast to an integer of 32 bits"
  int k = (int)buf; // want "drops part of the address"
  uintptr_t whole = (uintptr_t)p;
  long l = (long)p;
  return h + k + (unsigned)whole + (unsigned)l + (unsigned)n;
}
"#,
    );
}

#[test]
fn char_array_index() {
    example(
        "char-array-index",
        r#"
int classify(const int *table, char c, unsigned char u, int i)
{
  int counts[256];
  counts[0] = table[c]; // want "`c` is a plain `char`"
  return counts[u] + table[i] + table[(unsigned char)c];
}
"#,
    );
}

#[test]
fn abs_argument_type() {
    example(
        "abs-argument-type",
        r#"
#include <stdlib.h>

long distance(long a, double d, int i)
{
  long x = abs(a); // want "`abs` takes an `int`, so this wider value is truncated"
  long y = abs(d); // want "loses its fraction"
  return x + y + abs(i) + labs(a);
}
"#,
    );
}

#[test]
fn loop_steps_other_variable() {
    example(
        "loop-steps-other-variable",
        r#"
void fill(int grid[4][4], int n, int m)
{
  int i, j;
  for (i = 0; i < n; i++)
    for (j = 0; j < m; i++) // want "the loop tests `j` but its step changes `i`"
      grid[i][j] = 0;
  for (i = 0; i < n; j++)
    i = i + 2;
  for (i = 0; i < j; j--)
    grid[0][0] = i;
}
"#,
    );
}

#[test]
fn wrong_loop_direction() {
    example(
        "wrong-loop-direction",
        r#"
void clear(int *a, int n, unsigned u)
{
  int i;
  unsigned k;
  for (i = 0; i < n; i--) // want "`i` counts down, away from the bound"
    a[i] = 0;
  for (i = n; i >= 0; i++) // want "`i` counts up"
    a[i] = 1;
  for (k = u - 1; k < u; k--)
    a[k] = 2;
  for (i = n - 1; i >= 0; i--)
    a[i] = 3;
}
"#,
    );
}

#[test]
fn nested_loop_same_counter() {
    example(
        "nested-loop-same-counter",
        r#"
void scan(int *a, int n, int m)
{
  int i, j;
  for (i = 0; i < n; i++) {
    for (i = 0; i < m; i++) { // want "this inner loop starts `i` over"
      a[i] = 0;
    }
    for (j = 0; j < m; j++)
      a[j] = 1;
  }
}
"#,
    );
}

#[test]
fn strlen_offset_allocation() {
    example(
        "strlen-offset-allocation",
        r#"
#include <stdlib.h>
#include <string.h>

char *copy(const char *s)
{
  char *a = malloc(strlen(s + 1)); // want "`+ 1` is added to the string, not to its length"
  char *b = malloc(strlen(s) + 1);
  free(a);
  return b;
}
"#,
    );
}

#[test]
fn memset_character_zero() {
    example(
        "memset-character-zero",
        r#"
#include <string.h>

void clear(char *buf, int n)
{
  memset(buf, '0', n); // want "`'0'` is the digit zero"
  memset(buf, 0, n);
  memset(buf, '\0', n);
}
"#,
    );
    let (out, applicabilities) = fixes::fixed(
        "memset-character-zero",
        "#include <string.h>\nvoid f(char *b)\n{\n  memset(b, '0', 4);\n}\n",
    );
    assert_eq!(out, "#include <string.h>\nvoid f(char *b)\n{\n  memset(b, 0, 4);\n}\n");
    assert_eq!(applicabilities, [Applicability::Unsafe]);
}

#[test]
fn address_as_condition() {
    example(
        "address-as-condition",
        r#"
static int handler(int x)
{
  return x;
}

int run(char *p, int n)
{
  char buf[16];
  int count = 0;
  if (buf) // want "the array `buf` is never NULL"
    count++;
  if (handler && n) // want "the function `handler` is never NULL"
    count++;
  if (&count) // want "the address of `count` is never NULL"
    count++;
  if (p && buf[0])
    count++;
  return count + handler(n);
}
"#,
    );
}

#[test]
fn assert_string_literal() {
    example(
        "assert-string-literal",
        r#"
#include <assert.h>

void check(int n)
{
  assert("n is positive"); // want "a string literal is never NULL"
  assert(n > 0 && "n is positive");
  assert(!"unreachable");
}
"#,
    );
}

#[test]
fn multi_character_constant() {
    example(
        "multi-character-constant",
        r#"
int is_newline(int c)
{
  int a = c == '\n\r'; // want "this character constant holds 2 characters"
  return a || c == '\n' || c == '\x41';
}
"#,
    );
}

#[test]
fn comment_opens_inside_comment() {
    example(
        "comment-opens-inside-comment",
        r#"
/* first part /* second part */ // want "this `/*` is inside a comment"
/* the files in src/*.c are listed */
int x;
"#,
    );
}

#[test]
fn line_comment_continued() {
    let text = "int f(int n)\n{\n  // the path is C:\\temp\\\n  n++;\n  // a picture: \\\n  // more of it\n  return n;\n}\n";
    let rule = common::rule("line-comment-continued");
    let report = tx0_rule::testing::run(&tx0_c_rules::pack_with(Vec::new()), rule.as_ref(), text);
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert!(report.findings[0].message.contains("ends in a backslash"));
    assert_eq!(&text[report.findings[0].span.start as usize..][..2], "//");
}

#[test]
fn comparison_outside_type_range() {
    example(
        "comparison-outside-type-range",
        r#"
int check(unsigned char b, signed char s, char c, short h, int i)
{
  int n = 0;
  if (b == 256) // want "`b` holds only values from 0 to 255, so this comparison is always false"
    n++;
  if (s < 200) // want "always true"
    n++;
  if (c != 300) // want "from -128 to 255"
    n++;
  if (h > 40000) // want "always false"
    n++;
  if (c == 200 || b == 255 || b >= 0 || i == 256)
    n++;
  return n;
}
"#,
    );
}

#[test]
fn sizeof_division_mismatch() {
    example(
        "sizeof-division-mismatch",
        r#"
static const char *names[] = { "a", "b" };
static int ids[] = { 1, 2 };

unsigned count(void)
{
  unsigned a = sizeof(names) / sizeof(ids[0]); // want "the size of `names` is divided by the size of an element of `ids`"
  unsigned b = sizeof(names) / sizeof(names[0]);
  unsigned c = sizeof(ids) / sizeof(*ids);
  return a + b + c;
}
"#,
    );
}

#[test]
fn sizeof_literal() {
    example(
        "sizeof-literal",
        r#"
unsigned sizes(void)
{
  unsigned a = sizeof('x'); // want "a character constant is an `int` in C"
  unsigned b = sizeof(256); // want "not the number it is"
  unsigned c = sizeof("abc");
  return a + b + c + sizeof(char);
}
"#,
    );
}

#[test]
fn invalid_open_mode() {
    example(
        "invalid-open-mode",
        r#"
#include <stdio.h>

void open_all(const char *path)
{
  FILE *a = fopen(path, "rw"); // want "is not a mode the C library defines"
  FILE *b = fopen(path, "+r"); // want "is not a mode"
  FILE *c = fopen(path, "r+b");
  FILE *d = fopen(path, "we");
  fclose(a);
  fclose(b);
  fclose(c);
  fclose(d);
}
"#,
    );
}

#[test]
fn chained_comparison() {
    example(
        "chained-comparison",
        r#"
int in_range(int x, int lo, int hi)
{
  if (lo <= x <= hi) // want "the first comparison gives 0 or 1"
    return 1;
  return lo <= x && x <= hi && (x < hi) == 1;
}
"#,
    );
}

#[test]
fn code_before_first_case() {
    example(
        "code-before-first-case",
        r#"
int apply(int op, int a)
{
  switch (op) {
    a++; // want "this statement comes before the first label"
  case 1:
    return a;
  default:
    return 0;
  }
}

int setup(int op)
{
  switch (op) {
    int value = 4; // want "its initializer never runs"
  case 1:
    return 1;
  }
  switch (op) {
    int plain;
  case 2:
    plain = 2;
    return plain;
  }
  return 0;
}
"#,
    );
}

#[test]
fn pointer_ordered_with_zero() {
    example(
        "pointer-ordered-with-zero",
        r#"
int walk(char *p, int n)
{
  if (p > 0) // want "only tests whether `p` is not NULL"
    n++;
  if (p >= 0) // want "is always true"
    n++;
  if (n > 0 && p != 0)
    n++;
  return n;
}
"#,
    );
}

#[test]
fn character_compared_with_null() {
    example(
        "character-compared-with-null",
        r#"
#include <stddef.h>

int length(const char *s, char *p)
{
  int n = 0;
  while (s[n] != NULL) // want "a character is compared with `NULL`"
    n++;
  if (*s == NULL) // want "the null pointer"
    return 0;
  return n + (p == NULL);
}
"#,
    );
    let (out, applicabilities) = fixes::fixed(
        "character-compared-with-null",
        "#include <stddef.h>\nint f(const char *s)\n{\n  return *s == NULL;\n}\n",
    );
    assert!(out.contains("*s == '\\0'"), "{out}");
    assert_eq!(applicabilities, [Applicability::Safe]);
}

#[test]
fn impossible_mask_comparison() {
    example(
        "impossible-mask-comparison",
        r#"
int flags_set(int flags)
{
  if ((flags & 0x0f) == 0x10) // want "the result of `&` with 0xf can never equal 0x10, so this is always false"
    return 1;
  if ((flags | 4) != 2) // want "always true"
    return 2;
  return (flags & 0x0f) == 0x01;
}
"#,
    );
}
