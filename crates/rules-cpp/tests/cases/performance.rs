//! performance

use super::common;

use common::example;

#[test]
fn return_std_move() {
    example(
        "return-std-move",
        r#"
#include <string>
#include <utility>
#include <vector>

std::vector<int> collect(std::vector<int> seed) {
  std::vector<int> out;
  out.push_back(1);
  if (seed.empty())
    return std::move(out); // want "`std::move` on the returned `out` prevents copy elision"
  return std::move(seed); // want "the returned parameter `seed` is redundant"
}

struct Box {
  std::string label;
  std::string take() { return std::move(label); }
};
"#,
    );
}

#[test]
fn move_of_const() {
    example(
        "move-of-const",
        r#"
#include <string>
#include <utility>

void store(std::string s);

void hand_over(const std::string &name, std::string other) {
  const std::string local = "x";
  store(std::move(name)); // want "`name` is `const`, so `std::move` copies it"
  store(std::move(local)); // want "`local` is `const`"
  store(std::move(other));
}
"#,
    );
}

#[test]
fn const_value_return() {
    example(
        "const-value-return",
        r#"
#include <string>

const std::string label(int n); // want "returned by `const` value"
const std::string &cached();
const char *raw();
std::string plain();
"#,
    );
}
