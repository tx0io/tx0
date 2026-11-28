//! exceptions

use super::common;

use common::example;

#[test]
fn catch_by_value() {
    example(
        "catch-by-value",
        r#"
#include <stdexcept>

void run();

int guarded() {
  try {
    run();
  } catch (std::runtime_error e) { // want "the exception is caught as a copy of `std::runtime_error`"
    return 1;
  } catch (const std::logic_error &e) {
    return 2;
  } catch (int code) {
    return code;
  } catch (const char *message) {
    return 3;
  }
  return 0;
}
"#,
    );
}

#[test]
fn rethrow_copy() {
    example(
        "rethrow-copy",
        r#"
#include <stdexcept>

void run();
void log(const std::exception &e);

void guarded() {
  try {
    run();
  } catch (std::exception &e) {
    log(e);
    throw e; // want "throws a copy of the caught exception"
  }
  try {
    run();
  } catch (std::exception &e) {
    throw;
  }
}
"#,
    );
}

#[test]
fn throw_literal() {
    example(
        "throw-literal",
        r#"
#include <stdexcept>

void check(int n) {
  if (n < 0)
    throw "negative"; // want "is thrown as the exception"
  if (n == 0)
    throw 0; // want "`0` is thrown"
  if (n > 9)
    throw std::out_of_range("large");
}
"#,
    );
}

#[test]
fn dynamic_exception_specification() {
    example(
        "dynamic-exception-specification",
        r#"
#include <stdexcept>

void quiet() throw(); // want "this is a dynamic exception specification"
void loud() throw(std::runtime_error); // want "this is a dynamic exception specification"
void modern() noexcept;
"#,
    );
}

#[test]
fn throw_in_destructor() {
    example(
        "throw-in-destructor",
        r#"
#include <stdexcept>

void flush();

class File {
 public:
  ~File() {
    if (open_)
      throw std::runtime_error("still open"); // want "this exception leaves a destructor"
  }

 private:
  bool open_ = false;
};

class Buffer {
 public:
  ~Buffer();
};

Buffer::~Buffer() {
  try {
    flush();
    throw std::runtime_error("caught below");
  } catch (...) {
  }
}
"#,
    );
}

#[test]
fn throw_in_noexcept() {
    example(
        "throw-in-noexcept",
        r#"
#include <stdexcept>

int parse(const char *s) noexcept {
  if (!s)
    throw std::invalid_argument("null"); // want "leaves a `noexcept` function"
  return 0;
}

int careful(const char *s) noexcept {
  try {
    if (!s)
      throw std::invalid_argument("null");
  } catch (...) {
    return -1;
  }
  auto fail = [] { throw std::runtime_error("later"); };
  (void)fail;
  return 0;
}
"#,
    );
}

#[test]
fn empty_catch() {
    example(
        "empty-catch",
        r#"
void run();

void quiet() {
  try {
    run();
  } catch (...) {} // want "this handler ignores the exception"

  try {
    run();
  } catch (...) {
    // shutting down; nothing to report to
  }
}
"#,
    );
}

#[test]
fn catch_only_rethrows() {
    example(
        "catch-only-rethrows",
        r#"
void run();
void report();

void pointless() {
  try {
    run();
  } catch (...) {
    throw; // want "this handler only rethrows"
  }
  try {
    run();
  } catch (int) {
    throw;
  } catch (...) {
    report();
  }
}
"#,
    );
}
