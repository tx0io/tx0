use super::common;

use common::example;

#[test]
fn format_arguments() {
    example(
        "format-arguments",
        r#"
#include <stdio.h>
#include <inttypes.h>

void report(FILE *f, const char *name, int count, char *buf, size_t size, long id)
{
  printf("%s has %d items\n", name); // want "the format asks for 2 arguments but `printf` gets 1"
  fprintf(f, "%s\n", name, count); // want "the format uses 1 argument but `fprintf` gets 2"
  snprintf(buf, size, "%d-%d", count); // want "asks for 2 arguments but `snprintf` gets 1"
  sprintf(buf, "%*d|%.*s", count, count); // want "asks for 4 arguments but `sprintf` gets 2"
  printf("100%%\n");
  printf("%s: %m\n", name);
  printf("%-10s|%08.3f|%lld|%zu\n", name, 1.5, (long long)id, size);
  printf("%" PRId64 "\n", id);
  printf("%1$s %1$s\n", name);
  printf("%pS\n", name);
  printf("%k\n", count);
  printf(name, count);
  printf("a" "%d" "b\n", count);
  printf("a" "%d" "%d\n", count); // want "asks for 2 arguments but `printf` gets 1"
}
"#,
    );
}

#[test]
fn arguments_that_may_be_several_are_not_counted_short() {
    example(
        "format-arguments",
        r#"
#include <stdio.h>

#define PAIR(x) (int)((x) >> 32), (int)(x)

struct lsn { long v; };

void show(long v, struct lsn l)
{
  printf("%X/%X\n", PAIR(v));
  printf("%X/%X\n", PAIR_OF_LSN);
  printf("%X/%X\n", v); // want "asks for 2 arguments but `printf` gets 1"
  printf("%X\n", PAIR(v), v); // want "uses 1 argument but `printf` gets 2"
}
"#,
    );
}

#[test]
fn functions_declared_in_the_file_are_left_alone() {
    example(
        "format-arguments",
        r#"
int printf(const char *format, ...);

void f(int n)
{
  printf("%d %d\n", n);
}
"#,
    );
}
