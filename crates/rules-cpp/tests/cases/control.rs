//! The rules about control flow that C++ adds.

use super::common;

use common::example;

#[test]
fn switch_misses_enumerator() {
    example(
        "switch-misses-enumerator",
        r#"
enum class Color { Red, Green, Blue };

int code(Color c) {
  switch (c) { // want "the `switch` over `Color` leaves out Blue"
  case Color::Red:
    return 1;
  case Color::Green:
    return 2;
  }
  switch (c) {
  case Color::Red:
    return 3;
  default:
    return 4;
  }
}
"#,
    );
}

#[test]
fn assert_always_true() {
    example(
        "assert-always-true",
        r#"
#include <cassert>

int pick(int n) {
  if (n > 0)
    return n;
  assert("negative values are not expected"); // want "tests a string literal, which is always true"
  assert(!"never");
  return 0;
}
"#,
    );
}

#[test]
fn loop_variable_too_small() {
    example(
        "loop-variable-too-small",
        r#"
#include <vector>

void fill(std::vector<int> &v, int n) {
  for (short i = 0; i < n; ++i) // want "the counter `i` is narrower than the bound"
    v.push_back(i);
  for (int i = 0; i < n; ++i)
    v.push_back(i);
  for (char c = 0; c < 10; ++c)
    v.push_back(c);
}
"#,
    );
}

#[test]
fn continue_in_do_while_false() {
    example(
        "continue-in-do-while-false",
        r#"
int step(int n);

int run(int n) {
  int r = 0;
  do {
    if (n < 0)
      continue; // want "`continue` here leaves the `do`/`while (false)` block"
    for (int i = 0; i < n; i++) {
      if (i == 2)
        continue;
      r += step(i);
    }
  } while (false);
  return r;
}
"#,
    );
}

#[test]
fn loop_condition_never_changes() {
    example(
        "loop-condition-never-changes",
        r#"
int total(const int *v, int n) {
  int i = 0;
  int sum = 0;
  while (i < n) { // want "the loop never changes `i` and `n`"
    sum += v[i];
  }
  int j = 0;
  while (j < n) {
    sum += v[j];
    j++;
  }
  return sum;
}
"#,
    );
}
