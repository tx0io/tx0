//! The rules that follow functions on their paths, with the analysis of the C pack.

use super::common;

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
  if (f == nullptr)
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
fn null_on_some_path() {
    example(
        "null-on-some-path",
        r#"
#include <stdio.h>
#include <stddef.h>

struct config {
  int size;
};

int size_of(config *cfg)
{
  if (cfg == nullptr)
    fprintf(stderr, "no configuration\n");
  return cfg->size; // want "`cfg` may be NULL here"
}

int checked(config *cfg)
{
  if (cfg == nullptr)
    return 0;
  return cfg->size;
}

int same_test(config *cfg, int k)
{
  int size = 0;
  if (cfg != nullptr)
    size = 1;
  if (cfg != nullptr)
    size = cfg->size;
  return size + k;
}

int thrown(config *cfg)
{
  if (cfg == nullptr)
    throw 1;
  return cfg->size;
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

struct item {
  int key;
};

char *trim(char *out, int len)
{
  if (len == 0) {
    free(out);
    return out; // want "`out` is returned after it was freed"
  }
  return out;
}

item *drop(item *it, bool gone)
{
  if (gone)
    delete it;
  return it; // want "`it` is returned after it was freed"
}
"#,
    );
}
