//! Rules that C++ shares with C, on C++ code.

use super::common;

use common::example;

#[test]
fn self_initialization() {
    example(
        "self-initialization",
        r#"
struct Reply {
  int size;
};

class Buffer {
public:
  Buffer(int n) : size_(size_), used_(n) {} // want "the member `size_` is initialized with itself"
  Buffer(const Reply &reply, Reply const &results) : size_(reply.size), last_(results) {}
  Buffer(Reply const &last, int used) : last_(last), used_(used) {}

private:
  int size_;
  int used_;
  Reply last_;
};

template <class T, class V>
class Scoped {
public:
  Scoped(V T::*member) : member(member) {}

private:
  V T::*member;
};

#include <array>
#include <bitset>

struct Address {
  bool v4;
};

namespace {
template <unsigned long N>
int weight(std::array<unsigned char, N> const &addr) {
  int count = 0;
  for (unsigned long i = 0; i < addr.size() && addr[i] != 0xff; ++i) {
    std::bitset<8> b(addr[i]);
    count += 8 - static_cast<int>(b.count());
  }
  return count;
}
} // namespace

class Subnet {
public:
  Subnet(Address const &base, Address const &mask);

private:
  Address base;
  Address mask;
};

Subnet::Subnet(Address const &base, Address const &mask)
    : base(base), mask(mask) {
  bool same = base.v4 == mask.v4;
  (void)same;
}

Link::Link(Remote const &peer, Remote const &self) : peer(peer), self(self) {}

int count(int n) {
  int total = total; // want "`total` is initialized with itself"
  int copy = n;
  int same(same); // want "`same` is initialized with itself"
  int sum = total + n;
  return sum + copy + same;
}
"#,
    );
}

#[test]
fn missing_return_value() {
    example(
        "missing-return-value",
        r#"
#include <cstdlib>
#include <string>
#include <type_traits>
#include <vector>

enum class Kind { A, B };

[[noreturn]] void fail(const char *why);

namespace detail {
[[noreturn]] static void raise(const char *why) { std::abort(); }
}

int sign(int x) {
  if (x > 0)
    return 1;
  if (x < 0)
    return -1;
} // want "`sign` can reach its end without returning a value"

std::vector<int> make(int n) {
  if (n > 0)
    return std::vector<int>(n);
} // want "`make` can reach its end without returning a value"

int checked(int x) {
  if (x > 0)
    return x;
  fail("negative");
}

int nested(int x) {
  if (x > 0)
    return x;
  detail::raise("negative");
}

const char *name(Kind k) {
  switch (k) {
  case Kind::A:
    return "a";
  case Kind::B:
    return "b";
  }
}

template <class T>
typename std::enable_if<std::is_integral<T>::value>::type store(T value, std::vector<T> &out) {
  out.push_back(value);
}

template <class T>
std::enable_if_t<std::is_integral_v<T>> keep(T value, std::vector<T> &out) {
  out.push_back(value);
}

void throw_error(const char *why);

int from_header(int x) {
  if (x > 0)
    return x;
  throw_error("negative");
}

struct Holder {
  int value;
  Holder &operator=(const Holder &other) {
    value = other.value;
  } // want "`operator=` can reach its end without returning a value"
};

int chosen(int x) {
  if constexpr (sizeof(int) == 4) {
    return x;
  } else if constexpr (sizeof(int) == 8) {
    return x + 1;
  }
}

int thrown(int x) {
  if (x > 0)
    return x;
  throw x;
}

int main() {
  sign(1);
}
"#,
    );
}

#[test]
fn stream_not_closed() {
    example(
        "stream-not-closed",
        r#"
#include <cstdio>

int save(const char *path, const char *text) {
  FILE *f = fopen(path, "w");
  if (f == nullptr)
    return -1;
  if (fputs(text, f) < 0)
    return -1; // want "this returns without closing the stream `f`"
  return fclose(f);
}

FILE *opened(const char *path) {
  FILE *f = fopen(path, "r");
  return f;
}

int closed(const char *path) {
  FILE *f = fopen(path, "r");
  if (f == nullptr)
    return -1;
  int c = fgetc(f);
  fclose(f);
  return c;
}
"#,
    );
}

#[test]
fn maybe_uninitialized_read() {
    example(
        "maybe-uninitialized-read",
        r#"
int open_file(const char *path);

int descriptor(const char *path) {
  int fd;
  if (path != nullptr)
    fd = open_file(path);
  return fd; // want "`fd` may be read before a value is assigned to it"
}

int both(const char *path) {
  int fd;
  if (path != nullptr)
    fd = open_file(path);
  else
    fd = -1;
  return fd;
}

int guarded(const char *path) {
  int fd;
  if (path != nullptr)
    fd = open_file(path);
  if (path != nullptr)
    return fd;
  return -1;
}
"#,
    );
}

#[test]
fn hex_escape_swallows_digits() {
    example(
        "hex-escape-swallows-digits",
        r#"
const char *methods[] = {"GET", "\x01FIND"}; // want "the escape `\x01F` takes in `F`"
const char *control = "control\x01character"; // want "takes in `c`, the start of the word"
const char *mark = "\x0ff\x0fe";
const char *short_escape = "\x1b[0m";
const char *split = "\x01" "FIND";
const char *end = "a b \x01c";
"#,
    );
}

#[test]
fn impossible_mask_comparison() {
    example(
        "impossible-mask-comparison",
        r#"
bool low(unsigned flags) {
  return (flags & 0x0f) == 0x10; // want "can never equal 0x10, so this is always false"
}

bool set(unsigned mode) {
  return (mode | 4) != 2; // want "so this is always true"
}

bool fine(unsigned flags) {
  return (flags & 0xf0) == 0x10 || (flags | 4) == 6;
}
"#,
    );
}

#[test]
fn logical_operator_with_constant() {
    example(
        "logical-operator-with-constant",
        r#"
bool bit(unsigned flags) {
  return flags && 0x40; // want "`&&` treats `0x40` as true"
}

bool either(int a) {
  return a || 8; // want "`||` treats `8` as true"
}

bool fine(int value, int bytes) {
  bool range = (0x80 <= value && value < 0x800 && bytes > 2);
  return range || (value && 1) || (value & 0x40);
}
"#,
    );
}

#[test]
fn string_list_missing_comma() {
    example(
        "string-list-missing-comma",
        r#"
const char *colors[] = {
    "red",
    "green"
    "blue", // want "this string is joined to the one before it"
    "white",
    "black",
};

const char *lines[] = {
    "first line\n"
    "continued",
    "second",
    "third",
    "fourth",
};

const char *parts[] = {
    "a long path/"
    "continued",
    "each chunk "
    "returned",
    "x",
    "y",
};

const char *annotated[] = {
    "The data set is not usable" // Incompatible
    "here.",
    "Incompatible algorithm",
    "Unknown feature",
    "Other",
};

const char *spaced[] = {
    "one"
    " two",
    "three",
    "four",
    "five",
};
"#,
    );
}

#[test]
fn sizeof_division_mismatch() {
    example(
        "sizeof-division-mismatch",
        r#"
static const char *names[] = {"a", "b"};
static const int ids[] = {1, 2};

unsigned long counts() {
  unsigned long a = sizeof(names) / sizeof(ids[0]); // want "the size of `names` is divided by the size of an element of `ids`"
  unsigned long b = sizeof(names) / sizeof(names[0]);
  unsigned long c = sizeof ids / sizeof *ids;
  return a + b + c;
}
"#,
    );
}

#[test]
fn overflow_check_relies_on_wrap() {
    example(
        "overflow-check-relies-on-wrap",
        r#"
bool overflows(int len, int n) {
  return len + n < len; // want "relies on signed arithmetic on `len` wrapping"
}

bool past(const char *p, unsigned long n) {
  return p + n < p; // want "relies on pointer arithmetic on `p` wrapping"
}

bool wraps(unsigned len, unsigned n) {
  return len + n < len;
}

bool room(int len, int n, int max) {
  return n > max - len;
}
"#,
    );
}

#[test]
fn smart_pointer_of_c_allocation() {
    example(
        "smart-pointer-of-c-allocation",
        r#"
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>

struct FileCloser {
  void operator()(FILE *f) const { fclose(f); }
};

void use(const char *text, const char *path) {
  std::unique_ptr<char> copy(strdup(text)); // want "`std::unique_ptr` releases what `strdup` returns with `delete`, but it needs `free`"
  std::shared_ptr<FILE> file(fopen(path, "r")); // want "but it needs `fclose`"
  std::unique_ptr<char> later;
  later.reset(static_cast<char *>(malloc(16))); // want "but it needs `free`"
  std::unique_ptr<char, decltype(&free)> freed(strdup(text), &free);
  std::unique_ptr<FILE, FileCloser> closed(fopen(path, "r"));
  std::shared_ptr<FILE> shared(fopen(path, "r"), fclose);
  std::unique_ptr<char[]> owned(new char[16]);
}
"#,
    );
}
