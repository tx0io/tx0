//! Rules about mutexes, descriptors, comparators, header definitions and literals of the wrong kind.

mod common;

use common::example;

#[test]
fn mutex_locked_twice() {
    example(
        "mutex-locked-twice",
        r#"
#include <pthread.h>

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int counter;

void bump(void)
{
  pthread_mutex_lock(&lock);
  counter++;
  pthread_mutex_lock(&lock); // want "`&lock` is locked again without being unlocked since the last lock"
  pthread_mutex_unlock(&lock);
}
"#,
    );
}

#[test]
fn mutex_never_unlocked() {
    example(
        "mutex-never-unlocked",
        r#"
#include <pthread.h>

struct queue { pthread_mutex_t lock; int n; };

int take(struct queue *q)
{
  pthread_mutex_lock(&q->lock); // want "`&q->lock` is locked but never unlocked in `take`"
  return --q->n;
}

int put(struct queue *q)
{
  pthread_mutex_lock(&q->lock);
  int n = ++q->n;
  pthread_mutex_unlock(&q->lock);
  return n;
}
"#,
    );
}

#[test]
fn descriptor_tested_positive() {
    example(
        "descriptor-tested-positive",
        r#"
#include <fcntl.h>
#include <unistd.h>

int first_byte(const char *path)
{
  char c = 0;
  int fd = open(path, O_RDONLY);
  if (fd > 0) { // want "`fd` comes from `open`, for which 0 is a valid descriptor"
    read(fd, &c, 1);
    close(fd);
  }
  return c;
}
"#,
    );
}

#[test]
fn snprintf_result_accumulated() {
    example(
        "snprintf-result-accumulated",
        r#"
#include <stdio.h>

int list(char *buf, int size, const int *items, int n)
{
  int len = 0;
  for (int i = 0; i < n; i++)
    len += snprintf(buf + len, size - len, "%d,", items[i]); // want "`len` grows by what `snprintf` would have written"
  return len;
}
"#,
    );
}

#[test]
fn comparator_subtracts() {
    example(
        "comparator-subtracts",
        r#"
#include <stdlib.h>

static int by_value(const void *a, const void *b)
{
  return *(const int *)a - *(const int *)b; // want "`by_value` returns a difference, which overflows for distant values"
}

void sort(int *items, size_t n)
{
  qsort(items, n, sizeof *items, by_value);
}
"#,
    );
}

#[test]
fn char_literal_as_pointer() {
    example(
        "char-literal-as-pointer",
        r#"
int empty(const char *p)
{
  if (p == '\0') // want "`p` is a pointer but is used with the character '\0'"
    return 1;
  return *p == '\0';
}
"#,
    );
}

#[test]
fn string_literal_as_character() {
    example(
        "string-literal-as-character",
        r#"
int is_comma(char c)
{
  if (c == ",") // want "which is an address"
    return 1;
  return c == ',';
}
"#,
    );
}

#[test]
fn header_defines_function() {
    let rule = "header-defines-function";
    let text = "int clamp(int x)\n{\n  return x < 0 ? 0 : x;\n}\nstatic inline int twice(int x)\n{\n  return 2 * x;\n}\n";
    let found = common::findings_at(rule, "clamp.h", text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("`clamp` is defined in a header without `static` or `inline`"));
    assert!(common::findings_at(rule, "clamp.c", text).is_empty());
}

#[test]
fn allocation_result_cast() {
    example(
        "allocation-result-cast",
        r#"
#include <stdlib.h>

int *table(size_t n)
{
  return (int *)malloc(n * sizeof(int)); // want "the result of `malloc` is cast, which C does not need"
}
"#,
    );
}

#[test]
fn compare_with_empty_string() {
    example(
        "compare-with-empty-string",
        r#"
#include <string.h>

int blank(const char *name)
{
  return strcmp(name, "") == 0; // want "tests only the first character"
}
"#,
    );
}

#[test]
fn printf_of_plain_string() {
    example(
        "printf-of-plain-string",
        r#"
#include <stdio.h>

void show(const char *line)
{
  printf("%s", line); // want "`printf` copies one string here; `fputs(s, stdout)` does the same"
}
"#,
    );
}

#[test]
fn literal_given_to_writing_function() {
    example(
        "literal-given-to-writing-function",
        r#"
#include <stdlib.h>

int temp(void)
{
  return mkstemp("/tmp/dataXXXXXX"); // want "`mkstemp` writes into this string literal, which may not be modified"
}
"#,
    );
}

#[test]
fn endless_loop_without_exit() {
    example(
        "endless-loop-without-exit",
        r#"
void spin(void)
{
  int count = 0;
  for (;;) // want "this loop has no way out and spins forever"
    count++;
}
"#,
    );
}

#[test]
fn literal_copy_overflows_array() {
    example(
        "literal-copy-overflows-array",
        r#"
#include <string.h>

void label(void)
{
  char code[4];
  strcpy(code, "ABCD"); // want "`strcpy` writes 5 bytes into `code`, which holds 4"
  strcpy(code, "ABC");
}
"#,
    );
}
