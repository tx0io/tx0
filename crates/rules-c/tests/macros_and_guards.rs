//! Names that macros use or build, and sizes checked right before the call: the cases of
//! memcached, libexpat and libjpeg-turbo.

mod common;

use common::{example, example_at, example_plain, findings_at};

#[test]
fn variables_used_in_macro_bodies() {
    // libjpeg-turbo: `tmp0` is only used by `DO_FDCT`, which the function invokes.
    example_plain(
        "unused-variable",
        r#"
#define DO_FDCT() out = tmp0 + tmp1
int fdct(int a)
{
  int tmp0, tmp1, out;
  int lost; // want "`lost` is never used"
  tmp0 = a;
  tmp1 = a;
  DO_FDCT();
  return out;
}
"#,
    );
    example_plain(
        "dead-store",
        r#"
int next(int fd);

#define SUM() (this0e + 1)
int sum(int fd)
{
  int this0e, total;
  this0e = next(fd);
  total = SUM();
  return total;
}
int twice(int fd)
{
  int other;
  other = next(fd); // want "the value assigned to `other` is never read"
  other = next(fd);
  return other;
}
int cast(int fd)
{
  int lanes;
  lanes = (__vector unsigned short)next(fd);
  return lanes;
}
"#,
    );
}

#[test]
fn names_built_by_token_pasting() {
    // libjpeg-turbo bmpsizetest.c: `test_read_##EXT` calls `test_read_BMP`.
    example(
        "unused-static-function",
        r#"
#define TEST(EXT) test_read_##EXT(1)
static int test_read_BMP(int n)
{
  return n;
}
static int lonely(int n) // want "the static function `lonely` is never used"
{
  return n;
}
int main(void)
{
  return TEST(BMP);
}
"#,
    );
    // libexpat xmltok.c includes xmltok_ns.c, which calls the static functions.
    let included = "static int helper(int n)\n{\n  return n;\n}\n#include \"xmltok_ns.c\"\n";
    assert!(findings_at("unused-static-function", "xmltok.c", included).is_empty());
    // libjpeg-turbo jidctint-altivec.c: `in##71l` is an identifier, not the number `71l`.
    example_plain(
        "lowercase-long-suffix",
        r#"
#define DO_IDCT(in) in##71l = in##7
long big = 71l; // want "the suffix of `71l` is easily read as a digit"
"#,
    );
}

#[test]
fn macros_that_expand_to_case_labels() {
    // libexpat xmltok_impl.c: `INVALID_CASES(ptr, nextTokPtr)` expands to `case` labels.
    example_plain(
        "single-case-switch",
        r#"
int scan(int type, const char *ptr, const char **next)
{
  switch (type) {
    INVALID_CASES(ptr, next)
  case 1:
    return 1;
  }
  switch (type) { // want "this `switch` has a single `case`"
  case 2:
    return 2;
  }
  return 0;
}
"#,
    );
    example_plain(
        "unreachable-code",
        r#"
int scan(int type, const char *ptr, const char **next)
{
  switch (type) {
  case 1:
    return 1;
    INVALID_CASES(ptr, next)
  case 2:
    return 2;
  }
  return 0;
  type = 3; // want "this statement is never reached"
}
"#,
    );
}

#[test]
fn macros_defined_and_removed_in_one_function() {
    // libexpat: `#define LEAD_CASE(n) ...` and `#undef LEAD_CASE` in the same function.
    example_plain(
        "macro-defined-in-function",
        r#"
int lead(int n)
{
#define LEAD_CASE(k) case k: return k
  switch (n) {
    LEAD_CASE(2);
  }
#undef LEAD_CASE
#define STAYS 4 // want "`STAYS` is defined in a function but stays defined to the end of the file"
  return STAYS;
}
"#,
    );
}

#[test]
fn functions_whose_type_is_a_macro() {
    // libjpeg-turbo: `LOCAL(void)` expands to `static void`.
    example_at(
        "header-defines-function",
        "jdcoefct.h",
        r#"
LOCAL(void)
start_iMCU_row(int cinfo)
{
  (void)cinfo;
}

void exported(void) // want "`exported` is defined in a header without `static` or `inline`"
{
}
"#,
    );
}

#[test]
fn sizes_checked_before_the_allocation() {
    example(
        "allocation-size-product",
        r#"
#include <stdint.h>
#include <stdlib.h>

#define N_LINES 10
#define SIZE_PER_LINE 80

void *table(size_t n, size_t width, size_t height)
{
  void *a, *b, *c, *d, *e;
  if (n > SIZE_MAX / sizeof(int))
    return NULL;
  a = malloc(n * sizeof(int));
  if (width > JPEG_MAX_DIMENSION)
    return NULL;
  b = malloc(width * 3);
  c = malloc((N_LINES + 4) * SIZE_PER_LINE);
  d = malloc(sizeof(int) * IOV_MAX);
  e = malloc(height * sizeof(int)); // want "the size given to `malloc` is a product that is not checked for overflow"
  free(a);
  free(b);
  free(c);
  free(d);
  return e;
}
"#,
    );
}

#[test]
fn copies_whose_length_is_known() {
    example(
        "unbounded-string-copy",
        r#"
#include <string.h>

void copy(char *charset, char *dst, const char *arg, const char *src, const char *other)
{
  char small[8];
  strcpy(charset, "us-ascii");
  strcpy(small, "does not fit"); // want "`strcpy` does not know how large its destination is"
  if (strlen(arg) + 2 >= 1000)
    return;
  strcpy(dst, arg + 1);
  strcat(dst, " "); // want "`strcat` does not know how large its destination is"
  if (strlen(dst) + strlen(src) + 2 >= 1000)
    return;
  strcat(dst, " ");
  strcat(dst, src);
  strcpy(charset, other); // want "`strcpy` does not know how large its destination is"
}
"#,
    );
}
