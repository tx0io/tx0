//! lifetime

use super::common;

use common::example;

#[test]
fn pointer_into_temporary_string() {
    example(
        "pointer-into-temporary-string",
        r#"
#include <string>

void use(const char *p);

void show(int n, const std::string &name) {
  const char *text = std::to_string(n).c_str(); // want "`c_str()` points into a temporary string"
  const char *joined;
  joined = (name + "!").c_str(); // want "points into a temporary string"
  use(std::to_string(n).c_str());
  const char *fine = name.c_str();
  use(text);
  use(joined);
  use(fine);
}
"#,
    );
}

#[test]
fn view_of_temporary_string() {
    example(
        "view-of-temporary-string",
        r#"
#include <string>
#include <string_view>

void use(std::string_view v);

void show(int n, const std::string &name) {
  std::string_view number = std::to_string(n); // want "the view refers to a temporary string"
  std::string_view greeting(name + "!"); // want "the view refers to a temporary string"
  std::string_view kept = name;
  use(number);
  use(greeting);
  use(kept);
  use(std::to_string(n));
}
"#,
    );
}

#[test]
fn reference_to_local_returned() {
    example(
        "reference-to-local-returned",
        r#"
#include <string>

const std::string &label(int n) {
  std::string s = std::to_string(n);
  return s; // want "a reference to `s` is returned"
}

int &pick(int a, int &b) {
  if (a > 0)
    return a; // want "a reference to `a` is returned"
  return b;
}

std::string copy(int n) {
  std::string s = std::to_string(n);
  return s;
}
"#,
    );
}

#[test]
fn pointer_to_local_string_returned() {
    example(
        "pointer-to-local-string-returned",
        r#"
#include <string>
#include <string_view>

const char *name(int n) {
  std::string s = std::to_string(n);
  return s.c_str(); // want "a pointer into the local `s` is returned"
}

std::string_view view(int n) {
  std::string s = std::to_string(n);
  return s; // want "a view of the local `s` is returned"
}

const char *fixed() {
  static std::string s = "x";
  return s.c_str();
}
"#,
    );
}

#[test]
fn lambda_returned_with_reference_captures() {
    example(
        "lambda-returned-with-reference-captures",
        r#"
#include <functional>

std::function<int()> counter(int start) {
  int count = start;
  return [&count] { return ++count; }; // want "the returned lambda captures by reference"
}

std::function<int()> adder(int step) {
  return [step] { return step + 1; };
}
"#,
    );
}
