//! The rules about calls of the C library and how their results are used.

use super::common;

use common::{example, findings_at};

#[test]
fn comparison_result_as_one() {
    example(
        "comparison-result-as-one",
        r#"
#include <string.h>

int order(const char *a, const char *b)
{
  if (strcmp(a, b) == 1) // want "`strcmp` may return any positive or negative number, not just 1"
    return 1;
  if (memcmp(a, b, 4) != -1) // want "`memcmp` may return any positive or negative number, not just -1"
    return 2;
  return strcmp(a, b) > 0;
}
"#,
    );
}

#[test]
fn char_compared_with_eof() {
    example(
        "char-compared-with-eof",
        r#"
#include <stdio.h>

int count(FILE *f)
{
  char c;
  int i;
  int n = 0;
  while ((c = fgetc(f)) != EOF) // want "`c` is a `char`, which cannot hold `EOF` apart from the characters"
    n++;
  while ((i = fgetc(f)) != EOF)
    n++;
  return n;
}
"#,
    );
}

#[test]
fn feof_loop() {
    example(
        "feof-loop",
        r#"
#include <stdio.h>

void lines(FILE *f, char *buf, int n)
{
  while (!feof(f)) { // want "`feof` is true only after a read has failed"
    fgets(buf, n, f);
  }
  while (fgets(buf, n, f) != NULL)
    puts(buf);
}
"#,
    );
}

#[test]
fn ctype_plain_char() {
    example(
        "ctype-plain-char",
        r#"
#include <ctype.h>

int words(const char *p, unsigned char u)
{
  int n = 0;
  if (isspace(*p)) // want "`*p` is a `char`, which may be negative when given to `isspace`"
    n++;
  if (isspace((unsigned char)*p))
    n++;
  return n + isdigit(u);
}
"#,
    );
}

#[test]
fn assert_side_effect() {
    example(
        "assert-side-effect",
        r#"
#include <assert.h>

int next(int *p);

void check(int n, int *p)
{
  assert(n-- > 0); // want "this change happens only while assertions are on"
  assert(n > 0);
  assert(next(p) == 0);
}
"#,
    );
}

#[test]
fn errno_not_cleared() {
    example(
        "errno-not-cleared",
        r#"
#include <errno.h>
#include <stdlib.h>

long parse(const char *s, char **end)
{
  long n = strtol(s, end, 10); // want "`errno` is tested after `strtol` but not cleared before it"
  if (errno == ERANGE)
    return 0;
  return n;
}

long checked(const char *s, char **end)
{
  long n;
  errno = 0;
  n = strtol(s, end, 10);
  if (errno == ERANGE)
    return 0;
  return n;
}
"#,
    );
}

#[test]
fn strncmp_short_length() {
    example(
        "strncmp-short-length",
        r#"
#include <string.h>

int option(const char *arg)
{
  if (strncmp(arg, "--verbose", 6) == 0) // want "`strncmp` compares only 6 of the 9 characters of the literal"
    return 1;
  return strncmp(arg, "--verbose", 9) == 0;
}
"#,
    );
}

#[test]
fn open_create_without_mode() {
    example(
        "open-create-without-mode",
        r#"
#include <fcntl.h>

int make(const char *path)
{
  int a = open(path, O_WRONLY | O_CREAT); // want "`open` may create the file but is not given its permissions"
  int b = open(path, O_WRONLY | O_CREAT, 0644);
  int c = open(path, O_RDONLY);
  return a + b + c;
}
"#,
    );
}

#[test]
fn memset_value_truncated() {
    example(
        "memset-value-truncated",
        r#"
#include <string.h>

void fill(int *a, unsigned long n)
{
  memset(a, 1000, n); // want "`memset` fills bytes, so only the lowest byte of 1000 is used"
  memset(a, 0xff, n);
  memset(a, -1, n);
}
"#,
    );
}

#[test]
fn putenv_local_buffer() {
    example(
        "putenv-local-buffer",
        r#"
#include <stdio.h>
#include <stdlib.h>

static char kept[64];

void set(const char *value)
{
  char buf[64];
  snprintf(buf, sizeof(buf), "HOME=%s", value);
  putenv(buf); // want "the environment keeps pointing into the local array `buf`"
  snprintf(kept, sizeof(kept), "HOME=%s", value);
  putenv(kept);
}
"#,
    );
}

#[test]
fn strlen_in_loop_condition() {
    example(
        "strlen-in-loop-condition",
        r#"
#include <string.h>

int spaces(const char *s, char *t)
{
  int n = 0;
  unsigned long i;
  for (i = 0; i < strlen(s); i++) // want "`strlen` runs on every step of the loop"
    n += s[i] == ' ';
  for (i = 0; i < strlen(t); i++)
    strcpy(t, "x");
  return n;
}
"#,
    );
}

#[test]
fn non_reentrant_function() {
    example(
        "non-reentrant-function",
        r#"
#include <string.h>
#include <time.h>

void split(char *line, time_t t)
{
  char *word = strtok(line, " "); // want "`strtok` keeps its result in static storage"
  struct tm *tm = localtime(&t); // want "`localtime` keeps its result in static storage"
  (void)word;
  (void)tm;
}
"#,
    );
}

#[test]
fn unchecked_number_parse() {
    example(
        "unchecked-number-parse",
        r#"
#include <stdlib.h>

int port(const char *s, char **end)
{
  return atoi(s) + (int)strtol(s, end, 10); // want "`atoi` cannot report input that is not a number"
}
"#,
    );
}

#[test]
fn unnamed_lock() {
    example(
        "unnamed-lock",
        r#"
#include <mutex>

std::mutex m;
int counter;

void bump() {
  std::lock_guard<std::mutex>(m); // want "is a temporary and unlocks at the end of the statement"
  counter++;
}

void bump_twice() {
  std::unique_lock<std::mutex>{m}; // want "`std::unique_lock` is a temporary"
  std::lock_guard<std::mutex> held(m);
  counter += 2;
}
"#,
    );
}

#[test]
fn empty_result_discarded() {
    example(
        "empty-result-discarded",
        r#"
#include <vector>

void reset(std::vector<int> &items, std::vector<int> *other) {
  items.empty(); // want "`items.empty()` tests the container"
  other->empty(); // want "`other.empty()` tests"
  if (items.empty())
    items.push_back(1);
  bool none = other->empty();
  (void)none;
}
"#,
    );
}

#[test]
fn remove_without_erase() {
    example(
        "remove-without-erase",
        r#"
#include <algorithm>
#include <cstdio>
#include <vector>

void prune(std::vector<int> &v, int x) {
  std::remove(v.begin(), v.end(), x); // want "the result of `std::remove` is dropped"
  std::unique(v.begin(), v.end()); // want "`std::unique` is dropped"
  v.erase(std::remove_if(v.begin(), v.end(), [](int i) { return i < 0; }), v.end());
  std::remove("/tmp/scratch");
}
"#,
    );
}

#[test]
fn erase_one_after_remove() {
    example(
        "erase-one-after-remove",
        r#"
#include <algorithm>
#include <vector>

void prune(std::vector<int> &v, int x) {
  v.erase(std::remove(v.begin(), v.end(), x)); // want "erases only the first element after the result of `std::remove`"
  v.erase(std::remove(v.begin(), v.end(), x), v.end());
  v.erase(v.begin());
}
"#,
    );
}

#[test]
fn move_result_discarded() {
    example(
        "move-result-discarded",
        r#"
#include <algorithm>
#include <string>
#include <utility>
#include <vector>

void hand_over(std::string &s, std::vector<int> &a, std::vector<int> &b) {
  std::move(s); // want "`std::move(s)` has no effect by itself"
  std::move(a.begin(), a.end(), b.begin());
  std::string t = std::move(s);
}
"#,
    );
}

#[test]
fn auto_ptr() {
    example(
        "auto-ptr",
        r#"
#include <memory>

struct Node {};

void keep() {
  std::auto_ptr<Node> owner(new Node); // want "`std::auto_ptr` transfers ownership on copy"
  std::unique_ptr<Node> better(new Node);
}
"#,
    );
}

#[test]
fn removed_library_function() {
    example(
        "removed-library-function",
        r#"
#include <algorithm>
#include <functional>
#include <vector>

void mix(std::vector<int> &v) {
  std::random_shuffle(v.begin(), v.end()); // want "`std::random_shuffle` was removed in C++17"
  auto less_than_five = std::bind2nd(std::less<int>(), 5); // want "`std::bind2nd` was removed"
  (void)less_than_five;
}
"#,
    );
}

#[test]
fn self_move() {
    example(
        "self-move",
        r#"
#include <string>
#include <utility>

struct Holder {
  std::string name;
  void keep(std::string other) {
    name = std::move(name); // want "`name` is moved into itself"
    name = std::move(other);
  }
};
"#,
    );
}

#[test]
fn using_namespace_in_header() {
    let text = "#pragma once\nusing namespace std;\nnamespace app {\nusing namespace std::chrono_literals;\nusing namespace detail;\ninline void f() {\n  using namespace std;\n}\n}\n";
    let lines: Vec<usize> =
        findings_at("using-namespace-in-header", "include/app.hpp", text).into_iter().map(|f| f.0).collect();
    assert_eq!(lines, [2, 5]);
    assert!(findings_at("using-namespace-in-header", "src/app.cpp", text).is_empty());
}

#[test]
fn declaration_in_namespace_std() {
    example(
        "declaration-in-namespace-std",
        r#"
#include <functional>

struct Key { int id; };

namespace std {
template <> struct hash<Key> {
  size_t operator()(const Key &k) const { return k.id; }
};
int helper(const Key &k); // want "this adds a declaration to namespace `std`"
}
"#,
    );
}
