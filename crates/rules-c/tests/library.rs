//! The rules about calls of the C library and how their results are used.

mod common;

use common::example;

#[test]
fn comparison_result_as_one() {
    example(
        "comparison-result-as-one",
        r#"
#include <string.h>

int order(const char *a, const char *b)
{
  if (strcmp(a, b) == 1) // want "`strcmp` may return any positive or negative number, not just 1"
    return 1;
  if (memcmp(a, b, 4) != -1) // want "`memcmp` may return any positive or negative number, not just -1"
    return 2;
  return strcmp(a, b) > 0;
}
"#,
    );
}

#[test]
fn char_compared_with_eof() {
    example(
        "char-compared-with-eof",
        r#"
#include <stdio.h>

int count(FILE *f)
{
  char c;
  int i;
  int n = 0;
  while ((c = fgetc(f)) != EOF) // want "`c` is a `char`, which cannot hold `EOF` apart from the characters"
    n++;
  while ((i = fgetc(f)) != EOF)
    n++;
  return n;
}
"#,
    );
}

#[test]
fn feof_loop() {
    example(
        "feof-loop",
        r#"
#include <stdio.h>

void lines(FILE *f, char *buf, int n)
{
  while (!feof(f)) { // want "`feof` is true only after a read has failed"
    fgets(buf, n, f);
  }
  while (fgets(buf, n, f) != NULL)
    puts(buf);
}
"#,
    );
}

#[test]
fn ctype_plain_char() {
    example(
        "ctype-plain-char",
        r#"
#include <ctype.h>

int words(const char *p, unsigned char u)
{
  int n = 0;
  if (isspace(*p)) // want "`*p` is a `char`, which may be negative when given to `isspace`"
    n++;
  if (isspace((unsigned char)*p))
    n++;
  return n + isdigit(u);
}
"#,
    );
}

#[test]
fn assert_side_effect() {
    example(
        "assert-side-effect",
        r#"
#include <assert.h>

int next(int *p);

void check(int n, int *p)
{
  assert(n-- > 0); // want "this change happens only while assertions are on"
  assert(n > 0);
  assert(next(p) == 0);
}
"#,
    );
}

#[test]
fn errno_not_cleared() {
    example(
        "errno-not-cleared",
        r#"
#include <errno.h>
#include <stdlib.h>

long parse(const char *s, char **end)
{
  long n = strtol(s, end, 10); // want "`errno` is tested after `strtol` but not cleared before it"
  if (errno == ERANGE)
    return 0;
  return n;
}

long checked(const char *s, char **end)
{
  long n;
  errno = 0;
  n = strtol(s, end, 10);
  if (errno == ERANGE)
    return 0;
  return n;
}
"#,
    );
}

#[test]
fn strncmp_short_length() {
    example(
        "strncmp-short-length",
        r#"
#include <string.h>

int option(const char *arg)
{
  if (strncmp(arg, "--verbose", 6) == 0) // want "`strncmp` compares only 6 of the 9 characters of the literal"
    return 1;
  return strncmp(arg, "--verbose", 9) == 0;
}
"#,
    );
}

#[test]
fn open_create_without_mode() {
    example(
        "open-create-without-mode",
        r#"
#include <fcntl.h>

int make(const char *path)
{
  int a = open(path, O_WRONLY | O_CREAT); // want "`open` may create the file but is not given its permissions"
  int b = open(path, O_WRONLY | O_CREAT, 0644);
  int c = open(path, O_RDONLY);
  return a + b + c;
}
"#,
    );
}

#[test]
fn memset_value_truncated() {
    example(
        "memset-value-truncated",
        r#"
#include <string.h>

void fill(int *a, unsigned long n)
{
  memset(a, 1000, n); // want "`memset` fills bytes, so only the lowest byte of 1000 is used"
  memset(a, 0xff, n);
  memset(a, -1, n);
}
"#,
    );
}

#[test]
fn putenv_local_buffer() {
    example(
        "putenv-local-buffer",
        r#"
#include <stdio.h>
#include <stdlib.h>

static char kept[64];

void set(const char *value)
{
  char buf[64];
  snprintf(buf, sizeof(buf), "HOME=%s", value);
  putenv(buf); // want "the environment keeps pointing into the local array `buf`"
  snprintf(kept, sizeof(kept), "HOME=%s", value);
  putenv(kept);
}
"#,
    );
}

#[test]
fn strlen_in_loop_condition() {
    example(
        "strlen-in-loop-condition",
        r#"
#include <string.h>

int spaces(const char *s, char *t)
{
  int n = 0;
  unsigned long i;
  for (i = 0; i < strlen(s); i++) // want "`strlen` runs on every step of the loop"
    n += s[i] == ' ';
  for (i = 0; i < strlen(t); i++)
    strcpy(t, "x");
  return n;
}
"#,
    );
}

#[test]
fn non_reentrant_function() {
    example(
        "non-reentrant-function",
        r#"
#include <string.h>
#include <time.h>

void split(char *line, time_t t)
{
  char *word = strtok(line, " "); // want "`strtok` keeps its result in static storage"
  struct tm *tm = localtime(&t); // want "`localtime` keeps its result in static storage"
  (void)word;
  (void)tm;
}
"#,
    );
}

#[test]
fn unchecked_number_parse() {
    example(
        "unchecked-number-parse",
        r#"
#include <stdlib.h>

int port(const char *s, char **end)
{
  return atoi(s) + (int)strtol(s, end, 10); // want "`atoi` cannot report input that is not a number"
}
"#,
    );
}
