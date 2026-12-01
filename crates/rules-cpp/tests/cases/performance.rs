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

#[test]
fn size_compared_with_zero() {
    example(
        "size-compared-with-zero",
        r#"
#include <string>
#include <vector>

bool check(const std::vector<int> &v, const std::string &s) {
  if (v.size() == 0) // want "`v.empty()` says it directly"
    return false;
  if (s.length() > 0) // want "`!s.empty()` says it directly"
    return true;
  return v.size() > 1;
}
"#,
    );
    // The fix is offered only for standard containers: a view of another library may
    // have no `empty()`.
    let pack = tx0_cpp_rules::pack_with(Vec::new());
    let rule = super::common::rule("size-compared-with-zero");
    let text = "#include <vector>\nbool f(const std::vector<int> &v, fmt::string_view s) {\n  return v.size() == 0 || s.size() == 0;\n}\n";
    let report = tx0_rule::testing::run(&pack, rule.as_ref(), text);
    assert_eq!(report.findings.len(), 2);
    assert!(report.findings[0].fix.is_some() && report.findings[1].fix.is_none(), "{:?}", report.findings);
}

#[test]
fn empty_string_initializer() {
    example(
        "empty-string-initializer",
        r#"
#include <string>

void make() {
  std::string a = ""; // want "is initialized with"
  std::string b(""); // want "is initialized with"
  std::string c = "x";
  std::string d;
  (void)a;
  (void)b;
  (void)c;
  (void)d;
}
"#,
    );
}

#[test]
fn stream_endl() {
    example(
        "stream-endl",
        r#"
#include <iostream>

void print(int n) {
  for (int i = 0; i < n; i++)
    std::cout << i << std::endl; // want "`std::endl` flushes the stream"
  std::cout << "done\n";
}
"#,
    );
}

#[test]
fn find_with_one_character_string() {
    example(
        "find-with-one-character-string",
        r#"
#include <string>

bool dotted(const std::string &name) {
  return name.find(".") != std::string::npos; // want "search for the character '.' rather than a string of one"
}

bool spaced(const std::string &name) { return name.find(' ') != std::string::npos; }
"#,
    );
}

#[test]
fn string_append_by_concatenation() {
    example(
        "string-append-by-concatenation",
        r#"
#include <string>

std::string join(std::string out, const std::string &part) {
  out = out + part; // want "`out` is copied to append to it"
  out += part;
  return out;
}
"#,
    );
}

#[test]
fn postfix_increment_of_iterator() {
    example(
        "postfix-increment-of-iterator",
        r#"
#include <map>
#include <vector>

int sum(const std::vector<int> &v, const std::map<int, int> &m) {
  int total = 0;
  for (auto it = v.begin(); it != v.end(); it++) // want "the iterator is copied by postfix `++`"
    total += *it;
  for (std::map<int, int>::const_iterator it = m.begin(); it != m.end(); ++it)
    total += it->second;
  for (int i = 0; i < 3; i++)
    total += i;
  return total;
}
"#,
    );
}

#[test]
fn emplace_of_temporary() {
    example(
        "emplace-of-temporary",
        r#"
#include <utility>
#include <vector>

void fill(std::vector<std::pair<int, int>> &v) {
  v.emplace_back(std::make_pair(1, 2)); // want "`emplace_back` gets a temporary from `std::make_pair`"
  v.emplace_back(3, 4);
}
"#,
    );
}

#[test]
fn heavy_parameter_copied() {
    example(
        "heavy-parameter-copied",
        r#"
#include <string>
#include <utility>
#include <vector>

bool has(std::vector<int> values, int x) { // want "`values` is a `std::vector` copied at each call and only read"
  for (size_t i = 0; i < values.size(); i++)
    if (values[i] == x)
      return true;
  return false;
}

struct Person {
  std::string name;
  void rename(std::string n) { name = std::move(n); }
};

std::string shout(std::string s) {
  s += "!";
  return s;
}
"#,
    );
}

#[test]
fn range_for_copies_element() {
    example(
        "range-for-copies-element",
        r#"
#include <iostream>
#include <string>
#include <vector>

void print(const std::vector<std::string> &names) {
  for (std::string name : names) // want "each element is copied into the `std::string` `name` and only read"
    std::cout << name;
  for (const std::string &name : names)
    std::cout << name;
  for (std::string name : names) {
    name += "!";
    std::cout << name;
  }
}
"#,
    );
}

#[test]
fn redundant_c_str_copy() {
    example(
        "redundant-c-str-copy",
        r#"
#include <string>

std::string copy(const std::string &s) {
  std::string t = s.c_str(); // want "copied through `c_str()`"
  std::string u = s;
  return t + u;
}
"#,
    );
}

#[test]
fn move_operation_without_noexcept() {
    example(
        "move-operation-without-noexcept",
        r#"
#include <string>

class Buffer {
 public:
  Buffer(Buffer &&other) : data(std::move(other.data)) {} // want "the move constructor is not `noexcept`"
  Buffer &operator=(Buffer &&other) noexcept;
  Buffer(const Buffer &other) = default;
  std::string data;
};

class Fine {
 public:
  Fine(Fine &&) = default;
};
"#,
    );
}

#[test]
fn strlen_of_c_str() {
    example(
        "strlen-of-c-str",
        r#"
#include <cstring>
#include <string>

std::size_t width(const std::string &name, const char *raw) {
  return std::strlen(name.c_str()) + std::strlen(raw); // want "`strlen` measures a string whose length is known"
}
"#,
    );
}

#[test]
fn linear_search_in_associative_container() {
    example(
        "linear-search-in-associative-container",
        r#"
#include <algorithm>
#include <set>
#include <vector>

bool known(const std::set<int> &ids, const std::vector<int> &list, int id) {
  bool a = std::find(ids.begin(), ids.end(), id) != ids.end(); // want "`std::find` searches `ids` element by element"
  bool b = std::find(list.begin(), list.end(), id) != list.end();
  return a && b;
}
"#,
    );
}
