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
#include <sstream>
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

struct string_builder {
  std::string_view str() const;
};

void streams(std::ostringstream &out, const string_builder &sb) {
  std::string_view text = out.str(); // want "the view refers to a temporary string"
  // simdjson: this str() returns a view, not a new string
  std::string_view answer = sb.str();
  use(text);
  use(answer);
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

#[test]
fn use_after_move() {
    example(
        "use-after-move",
        r#"
#include <string>
#include <utility>
#include <vector>

void keep(std::string s);

void hand_over(std::string name, std::vector<int> items) {
  keep(std::move(name));
  if (name.empty()) // want "`name` is read after it was moved from"
    return;
  std::vector<int> other = std::move(items);
  items.clear();
  items.push_back(1);
}

// Operands that are not evaluated neither move nor read (folly, abseil).
void traits(std::string a, std::string b, std::string c) {
  static_assert(noexcept(std::string(std::move(a))), "");
  keep(a);
  using T = decltype(std::move(b));
  keep(b);
  keep(std::move(c));
  static_assert(sizeof(c) > 0, "");
  const std::string *p = &c;
  (void)p;
}
"#,
    );
}

#[test]
fn move_of_forwarding_reference() {
    example(
        "move-of-forwarding-reference",
        r#"
#include <utility>
#include <vector>

template <typename T>
void add(std::vector<T> &out, T &&value) {
  out.push_back(std::move(value)); // want "the forwarding reference `value` is moved"
}

template <typename T>
void put(std::vector<int> &out, std::vector<int> &&values) {
  out = std::move(values);
}
"#,
    );
}
