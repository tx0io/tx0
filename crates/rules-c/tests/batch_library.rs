//! Rules about calls of the C library, macros, declarations and privileges.

mod common;
mod fixes;

use common::{example, example_at};
use tx0_diagnostics::Applicability;

#[test]
fn time_in_narrow_integer() {
    example(
        "time-in-narrow-integer",
        r#"
#include <time.h>

long stamp(void)
{
  int now = time(NULL); // want "`now` has 32 bits, too few to hold the time after January 2038"
  unsigned later;
  time_t fine = time(NULL);
  long wide = time(NULL);
  later = time(NULL); // want "`later` has 32 bits"
  return now + later + fine + wide;
}
"#,
    );
}

#[test]
fn stream_character_in_char() {
    example(
        "stream-character-in-char",
        r#"
#include <stdio.h>

int first(FILE *f)
{
  char c = getchar(); // want "`getchar` returns an `int`, and `c` as a `char` cannot keep `EOF` apart"
  unsigned char u;
  int fine = fgetc(f);
  u = getc(f); // want "`u` as a `char`"
  return c + u + fine;
}
"#,
    );
}

#[test]
fn calloc_size_first() {
    example(
        "calloc-size-first",
        r#"
#include <stdlib.h>

struct item { int v; };

struct item *make(size_t count)
{
  struct item *a = calloc(sizeof(struct item), count); // want "the size of an element comes first here"
  struct item *b = calloc(count, sizeof(struct item));
  struct item *c = calloc(sizeof(struct item), 1);
  free(a);
  free(c);
  return b;
}
"#,
    );
    let (out, applicabilities) = fixes::fixed(
        "calloc-size-first",
        "#include <stdlib.h>\nvoid *f(size_t n)\n{\n  return calloc(sizeof(int), n);\n}\n",
    );
    assert!(out.contains("calloc(n, sizeof(int))"), "{out}");
    assert_eq!(applicabilities, [Applicability::Unsafe]);
}

#[test]
fn flush_input_stream() {
    example(
        "flush-input-stream",
        r#"
#include <stdio.h>

void prompt(void)
{
  fflush(stdin); // want "`fflush` is defined for output streams"
  fflush(stdout);
}
"#,
    );
}

#[test]
fn scanf_result_ignored() {
    example(
        "scanf-result-ignored",
        r#"
#include <stdio.h>

int read_number(const char *text)
{
  int n, m;
  scanf("%d", &n); // want "the number of values `scanf` stored is ignored"
  if (sscanf(text, "%d", &m) != 1)
    return -1;
  (void)scanf("%d", &m);
  return n + m;
}
"#,
    );
}

#[test]
fn narrow_product_widened() {
    example(
        "narrow-product-widened",
        r#"
#include <stddef.h>

long area(int width, int height, long scale)
{
  long bytes = width * height; // want "this product is computed in `int` and may overflow before it is stored in `bytes`"
  size_t n;
  int small = width * height;
  long fine = (long)width * height;
  n = width * height; // want "stored in `n`"
  return bytes + (long)n + small + fine + scale * width;
}
"#,
    );
}

#[test]
fn self_initialization() {
    example(
        "self-initialization",
        r#"
int count_up(int n)
{
  int total = total; // want "`total` is initialized with itself"
  int other = n;
  return total + other;
}
"#,
    );
}

#[test]
fn string_list_missing_comma() {
    example(
        "string-list-missing-comma",
        r#"
static const char *colors[] = {
  "red",
  "green"
  "blue", // want "this string is joined to the one before it"
  "white",
  "black",
};

static const char *help[] = {
  "usage: tool [options]",
  "  -v   verbose",
  "  -q   quiet",
  "  -h   " "help",
};
"#,
    );
}

#[test]
fn cast_drops_const() {
    example(
        "cast-drops-const",
        r#"
#include <stdlib.h>

char *unconst(const char *name, char *plain)
{
  char *s = (char *)name; // want "this cast drops the `const` of what `name` points to"
  free((void *)name);
  return s + (plain - (char *)plain);
}
"#,
    );
}

#[test]
fn switch_missing_enumerator() {
    example(
        "switch-missing-enumerator",
        r#"
enum color { RED, GREEN, BLUE, COLOR_MAX };

int value(enum color c)
{
  switch (c) { // want "this switch has no case for BLUE and no `default`"
  case RED:
    return 1;
  case GREEN:
    return 2;
  }
  switch (c) {
  case RED:
    return 3;
  default:
    return 4;
  }
}

int all(enum color c)
{
  switch (c) {
  case RED:
  case GREEN:
  case BLUE:
    return 1;
  }
  return 0;
}
"#,
    );
}

#[test]
fn signal_handler_unsafe_call() {
    example(
        "signal-handler-unsafe-call",
        r#"
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>

static volatile sig_atomic_t stop;

static void on_signal(int sig)
{
  printf("got %d\n", sig); // want "`printf` is not safe to call in the signal handler `on_signal`"
  stop = 1;
}

static void quiet(int sig)
{
  stop = sig;
}

void install(void)
{
  signal(SIGINT, on_signal);
  signal(SIGTERM, quiet);
  printf("installed\n");
}
"#,
    );
}

#[test]
fn implicit_int_function() {
    example(
        "implicit-int-function",
        r#"
compute(int n) // want "`compute` is defined without a return type"
{
  return n * 2;
}

int fine(int n)
{
  return compute(n);
}
"#,
    );
}

#[test]
fn header_defines_variable() {
    let rule = common::rule("header-defines-variable");
    let pack = tx0_c_rules::pack_with(Vec::new());
    let text = "#ifndef A_H\n#define A_H\nint retries = 3;\nstatic int local = 1;\nextern int shared;\nconst char *name = \"x\";\nint plain;\nint f(void);\n#endif\n";
    let effective = tx0_config::Effective {
        rule: rule.info().id.clone(),
        level: tx0_config::Level::Warning,
        params: std::collections::BTreeMap::default(),
        because: Vec::new(),
    };
    let today = tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 };
    let found =
        |path: &str| tx0_rule::check_file(&pack, &[(rule.as_ref(), &effective)], path, text, today).findings;
    let in_header = found("a.h");
    assert_eq!(in_header.len(), 2, "{in_header:?}");
    assert!(in_header[0].message.contains("`retries` is defined in a header"));
    assert!(found("a.c").is_empty());
}

#[test]
fn macro_trailing_semicolon() {
    example(
        "macro-trailing-semicolon",
        r#"
#define RESET(x) (x) = 0; // want "the body of `RESET` ends in a semicolon"
#define CLEAR(x) ((x) = 0)
int x;
"#,
    );
}

#[test]
fn macro_statements_unwrapped() {
    example(
        "macro-statements-unwrapped",
        r#"
#define SWAP(a, b) t = a; a = b; b = t // want "`SWAP` expands to several statements"
#define SWAP2(a, b) do { t = a; a = b; b = t; } while (0)
#define LOOP(i, n) for (i = 0; i < n; i++)
#define FIELDS(t) int t##_a; int t##_b;
int t;
"#,
    );
}

#[test]
fn large_stack_array() {
    example(
        "large-stack-array",
        r#"
void work(void)
{
  char buffer[1048576]; // want "`buffer` takes 1048576 bytes of stack, more than 65536"
  int table[256][256]; // want "takes 262144 bytes"
  static char kept[1048576];
  char small[4096];
  buffer[0] = kept[0] = small[0];
  table[0][0] = 0;
}
"#,
    );
}

#[test]
fn compare_result_as_condition() {
    example(
        "compare-result-as-condition",
        r#"
#include <string.h>

int same(const char *a, const char *b)
{
  if (strcmp(a, b)) // want "`strcmp` returns 0 for equal operands"
    return 0;
  if (!memcmp(a, b, 4)) // want "`memcmp` returns 0"
    return 1;
  return strcmp(a, b) == 0;
}
"#,
    );
}

#[test]
fn vfork_call() {
    example(
        "vfork-call",
        r#"
#include <unistd.h>

int spawn(char **argv)
{
  int pid = vfork(); // want "the child of `vfork` runs in the parent's memory"
  if (pid == 0)
    execv(argv[0], argv);
  return pid + fork();
}
"#,
    );
}

#[test]
fn group_dropped_after_user() {
    example(
        "group-dropped-after-user",
        r#"
#include <unistd.h>

void drop(uid_t uid, gid_t gid)
{
  setuid(uid);
  setgid(gid); // want "`setgid` comes after `setuid`"
}

void right(uid_t uid, gid_t gid)
{
  setgid(gid);
  setuid(uid);
}

void regain(gid_t gid)
{
  setuid(0);
  setgid(gid);
}

int revoke(int ouid, uid_t uid, gid_t gid)
{
  if (ouid && (setgid(gid) || setuid(uid)))
    return 1;
  if (ouid == 0 && (setgid(gid) || setuid(uid)))
    return 1;
  return 0;
}

void restore(uid_t saved_uid, gid_t saved_gid)
{
  setreuid(saved_uid, -1);
  setregid(saved_gid, -1);
}
"#,
    );
}

#[test]
fn hardcoded_ip_address() {
    example(
        "hardcoded-ip-address",
        r#"
const char *servers[] = {
  "10.20.30.40", // want "an IP address is written into the code"
  "172.16.0.1:8080", // want "an IP address"
  "127.0.0.1",
  "192.0.2.10",
  "1.2.3",
  "version 1.2.3.4",
};
"#,
    );
}

#[test]
fn obsolete_posix_function() {
    example(
        "obsolete-posix-function",
        r#"
#include <strings.h>
#include <unistd.h>
#include <string.h>

void pause_and_clear(char *buf, int n)
{
  bzero(buf, n); // want "`bzero` is obsolete in POSIX"
  usleep(100); // want "`usleep` is obsolete"
  memset(buf, 0, n);
}
"#,
    );
}

#[test]
fn header_defines_variable_example() {
    example_at(
        "header-defines-variable",
        "a.h",
        r#"
#ifndef A_H
#define A_H
int retries = 3; // want "`retries` is defined in a header"
static int local = 1;
extern int shared;
int f(void);
#endif
"#,
    );
}
