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
