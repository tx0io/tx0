//! Rules about names, redeclarations, literals and calls that run commands.

mod common;

use common::example;

#[test]
fn cplusplus_keyword_as_name() {
    example(
        "cplusplus-keyword-as-name",
        r#"
struct node {
  struct node *next;
  int class; // want "`class` is a keyword of C++"
};

int make(int new) // want "`new` is a keyword of C++"
{
  return new + 1;
}
"#,
    );
}

#[test]
fn library_function_defined() {
    example(
        "library-function-defined",
        r#"
#include <stddef.h>

size_t strlen(const char *s) // want "`strlen` is the name of a function of the C library"
{
  size_t n = 0;
  while (s[n])
    n++;
  return n;
}
"#,
    );
}

#[test]
fn parameter_names_differ() {
    example(
        "parameter-names-differ",
        r#"
int copy(char *dst, const char *src, int n);

int copy(char *src, const char *dst, int n) // want "`copy` names this parameter `dst` in its declaration but `src` here"
{
  for (int i = 0; i < n; i++)
    src[i] = dst[i];
  return n;
}
"#,
    );
}

#[test]
fn function_declared_twice() {
    example(
        "function-declared-twice",
        r#"
int area(int w, int h);
int volume(int w, int h, int d);
int area(int w, int h); // want "this function is already declared with the same text"
"#,
    );
}

#[test]
fn static_declared_defined_without() {
    example(
        "static-declared-defined-without",
        r#"
static int helper(int x);

int helper(int x) // want "`helper` is declared `static` but defined without it"
{
  return x + 1;
}
"#,
    );
}

#[test]
fn local_hides_global() {
    example(
        "local-hides-global",
        r#"
static int count;

int bump(int step)
{
  int count = step; // want "the local variable `count` hides a declaration at file scope"
  return count;
}

int total(void)
{
  return count;
}
"#,
    );
}

#[test]
fn unused_local_typedef() {
    example(
        "unused-local-typedef",
        r#"
int sum(const int *items, int n)
{
  typedef unsigned long wide; // want "the type `wide` is never used"
  int total = 0;
  for (int i = 0; i < n; i++)
    total += items[i];
  return total;
}
"#,
    );
}

#[test]
fn signal_function() {
    example(
        "signal-function",
        r#"
#include <signal.h>

void on_interrupt(int s);

void setup(void)
{
  signal(SIGINT, on_interrupt); // want "`signal` installs a handler whose behaviour differs between systems"
}
"#,
    );
}

#[test]
fn shell_command_call() {
    example(
        "shell-command-call",
        r#"
#include <stdlib.h>

int clean(void)
{
  return system("rm -rf /tmp/cache"); // want "`system` runs a command through the shell"
}
"#,
    );
}

#[test]
fn return_value_in_void_function() {
    example(
        "return-value-in-void-function",
        r#"
struct counter { int n; };

void reset(struct counter *c)
{
  if (!c)
    return 0; // want "this function returns `void` but this `return` gives a value"
  c->n = 0;
}
"#,
    );
}

#[test]
fn array_compared_with_null() {
    example(
        "array-compared-with-null",
        r#"
#include <stddef.h>

int named(void)
{
  char name[32];
  name[0] = 0;
  if (name == NULL) // want "`name` is an array, whose address is never null"
    return 0;
  return name[0] != 0;
}
"#,
    );
}

#[test]
fn pack_pragma_not_restored() {
    let rule = "pack-pragma-not-restored";
    let open = "#pragma pack(1)\nstruct wire { char tag; int value; };\n";
    let found = common::findings_at(rule, "wire.h", open);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("this packing is not restored before the end of the header"));
    let restored = "#pragma pack(push, 1)\nstruct wire { char tag; int value; };\n#pragma pack(pop)\n";
    assert!(common::findings_at(rule, "wire.h", restored).is_empty());
    let reset = "#pragma pack(1)\nstruct wire { char tag; int value; };\n#pragma pack()\n";
    assert!(common::findings_at(rule, "wire.h", reset).is_empty());
    assert!(common::findings_at(rule, "wire.c", open).is_empty());
}
#[test]
fn hex_escape_swallows_digits() {
    example(
        "hex-escape-swallows-digits",
        r#"
const char *clear_screen = "\x1b[2J";
const char *bold_e = "\x1bE"; // want "the escape `\x1bE` takes in all its hexadecimal digits"
"#,
    );
}

#[test]
fn unknown_escape_sequence() {
    example(
        "unknown-escape-sequence",
        r#"
const char *path = "C:\data"; // want "`\d` is not an escape the standard defines"
const char *ok = "line\n\ttab\\";
"#,
    );
}
