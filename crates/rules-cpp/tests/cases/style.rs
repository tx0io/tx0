//! style

use super::common;

use common::example;

#[test]
fn void_parameter_list() {
    example(
        "void-parameter-list",
        r#"
int count(void); // want "`(void)` means the same as `()` in C++"
int size();
void call(void (*callback)(void *));
"#,
    );
}

#[test]
fn unscoped_enum() {
    example(
        "unscoped-enum",
        r#"
enum Color { Red, Green }; // want "the enumeration `Color` is not scoped"
enum class Shape { Circle, Square };
enum { kLimit = 10 };
enum Forward : int;
"#,
    );
}

#[test]
fn static_in_anonymous_namespace() {
    example(
        "static-in-anonymous-namespace",
        r#"
namespace {
static int counter = 0; // want "`static` is implied inside an unnamed namespace"
int other = 0;
static void bump() { counter++; } // want "`static` is implied"
}
"#,
    );
}

#[test]
fn goto_statement() {
    example(
        "goto-statement",
        r#"
int find(const int *v, int n, int x) {
  for (int i = 0; i < n; i++)
    if (v[i] == x)
      goto found; // want "this jumps with `goto`"
  return -1;
found:
  return x;
}
"#,
    );
}

#[test]
fn lambda_default_capture() {
    example(
        "lambda-default-capture",
        r#"
int sum(int a, int b) {
  auto f = [=] { return a + b; }; // want "captures by default with `=`"
  auto g = [&] { return a; }; // want "captures by default with `&`"
  auto h = [a, &b] { return a + b; };
  return f() + g() + h();
}
"#,
    );
}

#[test]
fn unused_lambda_capture() {
    example(
        "unused-lambda-capture",
        r#"
int apply(int a, int b) {
  auto f = [a, &b] { return a; }; // want "`b` is captured but not used"
  auto g = [a] { return a * 2; };
  return f() + g();
}
"#,
    );
}

#[test]
fn null_macro() {
    example(
        "null-macro",
        r#"
#include <cstddef>

int *find(int *p) {
  if (p == NULL) // want "`NULL` is used where `nullptr` says pointer"
    return nullptr;
  return p;
}
"#,
    );
}

#[test]
fn typedef_declaration() {
    example(
        "typedef-declaration",
        r#"
#include <map>
#include <string>

typedef std::map<std::string, int> Index; // want "declared with `typedef`"
typedef void (*Callback)(int); // want "declared with `typedef`"
using Names = std::map<int, std::string>;
"#,
    );
}

#[test]
fn c_library_header() {
    example(
        "c-library-header",
        r#"
#include <stdio.h> // want "`<stdio.h>` is the C name of `<cstdio>`"
#include <cstring>
#include <unistd.h>
"#,
    );
}

#[test]
fn internal_library_header() {
    example(
        "internal-library-header",
        r#"
#include <bits/stdc++.h> // want "`<bits/stdc++.h>` is internal"
#include <vector>
"#,
    );
}

#[test]
fn source_file_included() {
    example(
        "source-file-included",
        r#"
#include "parser.cpp" // want "is included"
#include "parser.h"
#include "table.inc"
"#,
    );
}

#[test]
fn reserved_identifier() {
    example(
        "reserved-identifier",
        r#"
#define _CONFIG_H // want "`_CONFIG_H` is a reserved name"
int __count; // want "`__count` is a reserved name"
int _lower;
void run(int value);
"#,
    );
}

#[test]
fn mutable_global_variable() {
    example(
        "mutable-global-variable",
        r#"
int counter = 0; // want "the global `counter` can be changed from anywhere"
const int limit = 10;
constexpr double ratio = 1.5;
extern int shared;
namespace app {
char buffer[64]; // want "the global `buffer`"
int helper(int x);
}
"#,
    );
}

#[test]
fn macro_for_constant() {
    example(
        "macro-for-constant",
        r#"
#define BUFFER_SIZE 64 // want "the macro `BUFFER_SIZE` stands for a constant"
#define GREETING "hello" // want "the macro `GREETING` stands for a constant"
#define VERSION 3
#if VERSION > 2
int newer();
#endif
#define SQUARE(x) ((x) * (x))
"#,
    );
}

/// Each macro is looked for in the lines of `#if` and `#elif`, which are collected once:
/// searching the whole file for each one took minutes on generated files of half a million
/// lines.
#[test]
fn macro_for_constant_in_a_long_file() {
    use std::fmt::Write as _;
    use std::time::{Duration, Instant};
    let mut text = String::from("#if LIMIT_7 > 0\nint seven();\n#endif\n");
    for i in 0..100_000 {
        let _ = writeln!(text, "#define LIMIT_{i} {i}");
    }
    let started = Instant::now();
    let found = common::findings_at("macro-for-constant", "a.cpp", &text);
    assert!(started.elapsed() < Duration::from_secs(20), "took {:?}", started.elapsed());
    // Ten thousand per rule and file, and one that counts the rest.
    assert_eq!(found.len(), 10_001);
    assert!(found.iter().all(|(_, m)| !m.contains("`LIMIT_7`")));
}

#[test]
fn function_like_macro() {
    example(
        "function-like-macro",
        r#"
#define SQUARE(x) ((x) * (x)) // want "`SQUARE` is a function-like macro"
#define NAME_OF(x) #x
#define CONCAT(a, b) a##b
#define LIMIT 10
"#,
    );
}

#[test]
fn exit_skips_destructors() {
    example(
        "exit-skips-destructors",
        r#"
#include <cstdlib>

void fail(const char *message) {
  std::exit(1); // want "`exit` ends the program without destroying local objects"
}
"#,
    );
}

#[test]
fn printf_style_output() {
    example(
        "printf-style-output",
        r#"
#include <cstdio>

void show(int n) {
  std::printf("%d\n", n); // want "`printf` formats without type checks"
}
"#,
    );
}

#[test]
fn unused_parameter() {
    example(
        "unused-parameter",
        r#"
int scale(int value, int factor) { // want "the parameter `factor` is not used"
  return value * 2;
}

int keep(int value, int) { return value; }
"#,
    );
}

#[test]
fn const_value_parameter_in_declaration() {
    example(
        "const-value-parameter-in-declaration",
        r#"
void resize(const int width, const int &height); // want "`const` on a parameter taken by value"
void move(int x, const char *name);
"#,
    );
}

#[test]
fn std_bind() {
    example(
        "std-bind",
        r#"
#include <functional>

int add(int a, int b);

auto plus_one() {
  return std::bind(add, std::placeholders::_1, 1); // want "`std::bind` builds this callable"
}
"#,
    );
}

#[test]
fn auto_from_brace_list() {
    example(
        "auto-from-brace-list",
        r#"
void make() {
  auto one = {1}; // want "declares a `std::initializer_list`"
  auto two{2};
  auto three = 3;
  (void)one;
  (void)two;
  (void)three;
}
"#,
    );
}

#[test]
fn count_for_membership() {
    example(
        "count-for-membership",
        r#"
#include <map>
#include <string>

bool known(const std::map<std::string, int> &index, const std::string &key) {
  if (index.count(key)) // want "`index.count` tests membership"
    return true;
  return index.count(key) > 0; // want "`index.count` tests membership"
}
"#,
    );
}

#[test]
fn function_name_in_lambda() {
    example(
        "function-name-in-lambda",
        r#"
void log(const char *where);

void run() {
  auto report = [] { log(__func__); }; // want "`__func__` in a lambda names the lambda's call operator"
  report();
  log(__func__);
}
"#,
    );
}
