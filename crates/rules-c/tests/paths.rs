//! The rules that follow functions on their paths.

mod common;

use common::example;

#[test]
fn double_close() {
    example(
        "double-close",
        r#"
#include <stdio.h>
#include <dirent.h>

int save(const char *path, const char *text, int fail)
{
  FILE *f = fopen(path, "w");
  if (f == NULL)
    return -1;
  fputs(text, f);
  fclose(f);
  if (fail) {
    fclose(f); // want "`f` is closed a second time with `fclose`"
    return -1;
  }
  return 0;
}

void list(const char *path)
{
  DIR *d = opendir(path);
  if (!d)
    return;
  closedir(d);
  closedir(d); // want "`d` is closed a second time with `closedir`"
}

void reopened(const char *path)
{
  FILE *f = fopen(path, "r");
  if (!f)
    return;
  fclose(f);
  f = fopen(path, "r");
  if (f)
    fclose(f);
}
"#,
    );
}

#[test]
fn stream_not_closed() {
    example(
        "stream-not-closed",
        r#"
#include <stdio.h>

int save(const char *path, const char *text)
{
  FILE *f = fopen(path, "w");
  if (f == NULL)
    return -1;
  if (fputs(text, f) < 0)
    return -1; // want "this returns without closing the stream `f`"
  return fclose(f);
}

void peek(const char *path)
{
  char line[80];
  FILE *f = fopen(path, "r");
  if (f)
    fgets(line, sizeof line, f);
} // want "the function ends without closing the stream `f`"

FILE *open_log(const char *path)
{
  FILE *f = fopen(path, "a");
  return f;
}

void keep(FILE **out, const char *path)
{
  FILE *f = fopen(path, "r");
  *out = f;
}
"#,
    );
}

#[test]
fn null_on_some_path() {
    example(
        "null-on-some-path",
        r#"
#include <stdio.h>
#include <stddef.h>

struct config { int size; };

int size_of(struct config *cfg)
{
  if (cfg == NULL)
    fprintf(stderr, "no configuration\n");
  return cfg->size; // want "`cfg` may be NULL here"
}

int checked(struct config *cfg)
{
  if (cfg == NULL)
    return 0;
  return cfg->size;
}

int same_test(struct config *cfg, int k)
{
  int size = 0;
  if (cfg != NULL)
    size = 1;
  if (cfg != NULL)
    size = cfg->size;
  return size + k;
}
"#,
    );
}

#[test]
fn null_on_some_path_with_a_length_of_zero() {
    example(
        "null-on-some-path",
        r#"
#include <stddef.h>
#include <string.h>

struct list { int n; int *items; };

int global(const char *key)
{
  size_t len = key ? strlen(key) : 0;
  return (len > 2) && (key[len - 1] == 'G');
}

int sum(struct list *l)
{
  int total = 0;
  int n = l ? l->n : 0;
  for (int i = 0; i < n; i++)
    total += l->items[i];
  return total;
}

int merge(struct list *a, struct list *b)
{
  int cmp;
  if (a && b)
    cmp = a->n - b->n;
  else if (a)
    cmp = -1;
  else
    cmp = 1;
  if (cmp == 0)
    return a->n + b->n;
  return cmp;
}

int compare(struct list *a, struct list *b)
{
  if (!a && !b)
    return 0;
  if ((a == NULL) != (b == NULL))
    return (a == NULL) - (b == NULL);
  return a->n - b->n;
}

int first(struct list *l)
{
  int n = l ? l->n : 1;
  if (n > 0)
    return l->items[0]; // want "`l` may be NULL here"
  return 0;
}
"#,
    );
}

#[test]
fn null_dereference_after_growing_from_zero() {
    example(
        "null-dereference",
        r#"
#include <stdlib.h>

int fill(int n)
{
  int *items = NULL;
  size_t size = 0, allocated = 0;
  while (n-- > 0) {
    if (size >= allocated) {
      int *p = realloc(items, (allocated * 2 + 16) * sizeof(int));
      if (!p) {
        free(items);
        return -1;
      }
      items = p;
      allocated = allocated * 2 + 16;
    }
    items[size++] = n;
  }
  free(items);
  return 0;
}

int empty(void)
{
  int *items = NULL;
  int size = 0, allocated = 0;
  if (size < allocated)
    return 0;
  return items[0]; // want "`items` is dereferenced where it is NULL"
}
"#,
    );
}

#[test]
fn maybe_uninitialized_read() {
    example(
        "maybe-uninitialized-read",
        r#"
int open_file(const char *path);

int descriptor(const char *path)
{
  int fd;
  if (path != 0)
    fd = open_file(path);
  return fd; // want "`fd` may be read before a value is assigned to it"
}

int both(int k)
{
  int x;
  if (k)
    x = 1;
  else
    x = 2;
  return x;
}

int same_condition(int k)
{
  int x;
  int total = 0;
  if (k > 2)
    x = 5;
  if (k > 2)
    total = x;
  return total;
}
"#,
    );
}

#[test]
fn use_after_close() {
    example(
        "use-after-close",
        r#"
#include <stdio.h>

void finish(FILE *log, int verbose)
{
  fclose(log);
  if (verbose)
    fprintf(log, "done\n"); // want "`log` is used after it was closed"
}

void reopen(FILE *log, const char *path)
{
  fclose(log);
  log = fopen(path, "a");
  if (log)
    fputs("again\n", log);
}
"#,
    );
}

#[test]
fn return_freed_pointer() {
    example(
        "return-freed-pointer",
        r#"
#include <stdlib.h>

char *trim(char *out, int len)
{
  if (len == 0) {
    free(out);
    return out; // want "`out` is returned after it was freed"
  }
  return out;
}
"#,
    );
}

#[test]
fn dead_store() {
    example(
        "dead-store",
        r#"
int write_header(int fd);
int write_body(int fd);

int save(int fd)
{
  int err;
  err = write_header(fd); // want "the value assigned to `err` is never read"
  err = write_body(fd);
  return err;
}

int kept(int fd, int *out)
{
  int err;
  int *p = out;
  err = write_header(fd);
  if (err)
    return err;
  err = write_body(fd);
  *p = err;
  p = 0;
  return 0;
}
"#,
    );
}

#[test]
fn infinite_recursion() {
    example(
        "infinite-recursion",
        r#"
struct node { struct node *next; };

int count(struct node *n)
{
  return count(n) + 1; // want "`count` calls itself on every path"
}

int length(struct node *n)
{
  if (n == 0)
    return 0;
  return length(n->next) + 1;
}
"#,
    );
}

#[test]
fn missing_return_value() {
    example(
        "missing-return-value",
        r#"
#include <stdlib.h>

int sign(int x)
{
  if (x > 0)
    return 1;
  if (x < 0)
    return -1;
} // want "`sign` can reach its end without returning a value"

int checked(int x)
{
  if (x > 0)
    return 1;
  abort();
}

int forever(int x)
{
  while (1) {
    if (x > 3)
      return x;
    x++;
  }
}

void nothing(int x)
{
  if (x)
    return;
}
"#,
    );
}
