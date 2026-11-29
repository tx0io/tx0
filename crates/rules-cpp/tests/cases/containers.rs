//! containers

use super::common;

use common::example;

#[test]
fn container_changed_in_range_for() {
    example(
        "container-changed-in-range-for",
        r#"
#include <vector>

void grow(std::vector<int> &v, std::vector<int> &out) {
  for (int x : v) {
    if (x > 0)
      v.push_back(-x); // want "`v.push_back` changes the container the loop iterates"
  }
  for (int x : v)
    out.push_back(x);
  for (int x : v) {
    if (x == 0) {
      v.clear();
      break;
    }
  }
}
"#,
    );
}

#[test]
fn iterators_of_different_containers() {
    example(
        "iterators-of-different-containers",
        r#"
#include <algorithm>
#include <vector>

bool has(const std::vector<int> &a, const std::vector<int> &b, int x) {
  auto it = std::find(a.begin(), b.end(), x); // want "the range starts in `a` and ends in `b`"
  std::copy(a.begin(), a.end(), std::back_inserter(const_cast<std::vector<int> &>(b)));
  return it != a.end();
}
"#,
    );
}

#[test]
fn accumulate_truncates_to_integer() {
    example(
        "accumulate-truncates-to-integer",
        r#"
#include <numeric>
#include <vector>

double total(const std::vector<double> &prices, const std::vector<int> &counts) {
  double sum = std::accumulate(prices.begin(), prices.end(), 0); // want "computed as an integer"
  int n = std::accumulate(counts.begin(), counts.end(), 0);
  return sum + std::accumulate(prices.begin(), prices.end(), 0.0) + n;
}
"#,
    );
}

#[test]
fn string_find_as_condition() {
    example(
        "string-find-as-condition",
        r#"
#include <string>

bool has_dot(const std::string &name) {
  if (name.find('.')) // want "`name.find` is used as a condition"
    return true;
  return name.find('.') != std::string::npos;
}
"#,
    );
}

#[test]
fn string_literal_plus_integer() {
    example(
        "string-literal-plus-integer",
        r#"
#include <string>

std::string label(int id, const std::string &name) {
  std::string a = "id: " + id; // want "an integer is added to a string literal"
  std::string b = "x" + 'y'; // want "added to a string literal"
  std::string c = "id: " + std::to_string(id);
  std::string d = "name: " + name;
  return a + b + c + d;
}
"#,
    );
}

#[test]
fn string_from_null() {
    example(
        "string-from-null",
        r#"
#include <string>

void make() {
  std::string a = 0; // want "constructed from a null pointer"
  std::string b(nullptr); // want "constructed from a null pointer"
  std::string c;
  std::string d(3, 'x');
  (void)a;
  (void)b;
  (void)c;
  (void)d;
}
"#,
    );
}

#[test]
fn sizeof_container() {
    example(
        "sizeof-container",
        r#"
#include <cstring>
#include <vector>

void clear(std::vector<int> &v, int *raw) {
  std::memset(v.data(), 0, sizeof(v)); // want "`sizeof` gives the size of the `std::vector` object `v`"
  std::memset(raw, 0, sizeof(raw[0]));
}
"#,
    );
}

#[test]
fn erase_invalidates_loop_iterator() {
    example(
        "erase-invalidates-loop-iterator",
        r#"
#include <list>

void prune(std::list<int> &items) {
  for (auto it = items.begin(); it != items.end(); ++it) {
    if (*it < 0)
      items.erase(it); // want "`items.erase` invalidates the iterator the loop then increments"
  }
  for (auto it = items.begin(); it != items.end();) {
    if (*it == 0)
      it = items.erase(it);
    else
      ++it;
  }
}
"#,
    );
}

#[test]
fn string_position_in_int() {
    example(
        "string-position-in-int",
        r#"
#include <string>

bool dotted(const std::string &name) {
  int pos = name.find('.'); // want "narrowed to a type that cannot hold `npos`"
  auto at = name.find('.');
  return pos >= 0 && at != std::string::npos;
}
"#,
    );
}

#[test]
fn string_compared_with_null() {
    example(
        "string-compared-with-null",
        r#"
#include <string>

bool missing(const std::string &name, const char *raw) {
  return name == nullptr || raw == nullptr; // want "`name` is compared with a null pointer"
}

bool present(const std::string &name, const char *raw) {
  return !name.empty() && raw != nullptr;
}
"#,
    );
}

#[test]
fn string_constructor_arguments_swapped() {
    example(
        "string-constructor-arguments-swapped",
        r#"
#include <string>

void make() {
  std::string line('-', 40); // want "the character comes first and the count second"
  std::string fine(40, '-');
  (void)line;
  (void)fine;
}
"#,
    );
}
