//! classes

use super::common;

use common::{example, findings_at};

#[test]
fn this_compared_with_null() {
    example(
        "this-compared-with-null",
        r#"
struct Tree {
  int size() const {
    if (this == nullptr) // want "`this` is compared with null"
      return 0;
    if (!this) // want "`this` is compared with null"
      return 0;
    return count;
  }
  bool same(const Tree *other) const { return this == other; }
  int count = 0;
};
"#,
    );
}

#[test]
fn virtual_functions_without_virtual_destructor() {
    example(
        "virtual-functions-without-virtual-destructor",
        r#"
class Shape { // want "`Shape` has virtual functions and a public destructor that is not virtual"
 public:
  virtual double area() const = 0;
};

class Sound { // want "`Sound` has virtual functions"
 public:
  ~Sound();
  virtual void play();
};

class Good {
 public:
  virtual ~Good() = default;
  virtual void run();
};

class Guarded {
 public:
  virtual void run();

 protected:
  ~Guarded() = default;
};

class Leaf final {
 public:
  virtual void run();
};
"#,
    );
}

#[test]
fn virtual_call_in_constructor() {
    example(
        "virtual-call-in-constructor",
        r#"
class Widget {
 public:
  Widget() {
    init(); // want "the virtual function `init` is called while the object is built or destroyed"
    helper();
  }
  ~Widget();
  virtual void init();
  virtual void close();
  void helper();
};

Widget::~Widget() {
  this->close(); // want "the virtual function `close` is called"
  auto later = [this] { close(); };
  (void)later;
}
"#,
    );
}

#[test]
fn destructor_without_copy_operations() {
    example(
        "destructor-without-copy-operations",
        r#"
class Buffer {
 public:
  explicit Buffer(int n) : data_(new char[n]) {}
  ~Buffer() { delete[] data_; } // want "`Buffer` has a destructor but no copy constructor or copy assignment"

 private:
  char *data_;
};

class Handle {
 public:
  ~Handle() { release(); }
  Handle(const Handle &) = delete;
  Handle &operator=(const Handle &) = delete;
  void release();

 private:
  int fd_ = -1;
};

struct Plain {
  ~Plain() {}
  int value;
};
"#,
    );
}

#[test]
fn assignment_operator_return_type() {
    example(
        "assignment-operator-return-type",
        r#"
class Counter {
 public:
  void operator=(int v) { value = v; } // want "does not return a reference to the object"
  Counter &operator=(const Counter &other) {
    value = other.value;
    return *this;
  }
  int value = 0;
};
"#,
    );
}

#[test]
fn implicit_converting_constructor() {
    example(
        "implicit-converting-constructor",
        r#"
#include <initializer_list>

class Meters {
 public:
  Meters(double v) : value(v) {} // want "converts its argument to `Meters` implicitly"
  explicit Meters(int v) : value(v) {}
  Meters(const Meters &other) = default;
  Meters(std::initializer_list<double> parts);
  Meters(double a, double b);
  double value;
};
"#,
    );
}

#[test]
fn implicit_conversion_operator() {
    example(
        "implicit-conversion-operator",
        r#"
class Flag {
 public:
  operator bool() const { return set; } // want "`operator bool` converts implicitly"
  explicit operator int() const { return set ? 1 : 0; }
  bool set = false;
};
"#,
    );
}

#[test]
fn virtual_with_override() {
    example(
        "virtual-with-override",
        r#"
class Base {
 public:
  virtual ~Base() = default;
  virtual void run();
};

class Derived : public Base {
 public:
  virtual void run() override; // want "`virtual` is redundant"
};
"#,
    );
}

#[test]
fn virtual_default_argument() {
    example(
        "virtual-default-argument",
        r#"
class Logger {
 public:
  virtual ~Logger() = default;
  virtual void log(const char *message, int level = 0); // want "this virtual function has a default argument"
  void info(const char *message, int level = 1);
};
"#,
    );
}

#[test]
fn protected_data_member() {
    example(
        "protected-data-member",
        r#"
class Base {
 public:
  virtual ~Base() = default;

 protected:
  int count = 0; // want "this data member is `protected`"
  void bump();
  static int instances;
};
"#,
    );
}

#[test]
fn empty_destructor() {
    example(
        "empty-destructor",
        r#"
class Session {
 public:
  virtual ~Session() {} // want "the destructor has an empty body"
};

class Pool {
 public:
  ~Pool();
};

Pool::~Pool() {} // want "the destructor has an empty body"

class Kept {
 public:
  ~Kept() {
    // nothing to release yet
  }
};
"#,
    );
    // With a union member, `= default` would delete the destructor.
    example(
        "empty-destructor",
        r#"
#include <string>

union Slot {
  Slot() : n(0) {}
  ~Slot() {}
  int n;
  std::string s;
};

class Expected {
 public:
  ~Expected() {}
 private:
  union {
    int value;
    std::string error;
  };
};
"#,
    );
}

#[test]
fn member_initializer_order() {
    example(
        "member-initializer-order",
        r#"
class Range {
 public:
  Range(int n) : end_(begin_ + n), begin_(0) {} // want "`begin_` is initialized after `end_` here but before it in fact"
  Range() : begin_(0), end_(0) {}

 private:
  int begin_;
  int end_;
};
"#,
    );
}

#[test]
fn overloaded_logical_operator() {
    example(
        "overloaded-logical-operator",
        r#"
struct Condition {
  Condition operator&&(const Condition &other) const; // want "`operator&&` is overloaded"
  Condition operator!() const;
};
"#,
    );
}

#[test]
fn inline_member_definition() {
    example(
        "inline-member-definition",
        r#"
class Point {
 public:
  inline int x() const { return x_; } // want "`inline` is implied"
  int y() const { return y_; }

 private:
  int x_ = 0;
  int y_ = 0;
};
"#,
    );
}

#[test]
fn anonymous_namespace_in_header() {
    let text = "#pragma once\nnamespace {\nint helper();\n}\nnamespace detail {\nint other();\n}\n";
    let lines: Vec<usize> = findings_at("anonymous-namespace-in-header", "include/util.hpp", text)
        .into_iter()
        .map(|f| f.0)
        .collect();
    assert_eq!(lines, [2]);
    assert!(findings_at("anonymous-namespace-in-header", "src/a.cpp", text).is_empty());
}

#[test]
fn multiple_inheritance() {
    example(
        "multiple-inheritance",
        r#"
struct Readable { virtual ~Readable() = default; };
struct Writable { virtual ~Writable() = default; };
struct File : Readable, Writable {}; // want "derives from 2 base classes"
struct Socket : Readable {};
"#,
    );
}

#[test]
fn polymorphic_parameter_by_value() {
    example(
        "polymorphic-parameter-by-value",
        r#"
class Shape {
 public:
  virtual ~Shape() = default;
  virtual double area() const;
};

double twice(Shape s) { // want "`Shape` has virtual functions and is taken by value"
  return 2 * s.area();
}

double once(const Shape &s) { return s.area(); }
"#,
    );
}

#[test]
fn empty_default_constructor() {
    example(
        "empty-default-constructor",
        r#"
class Point {
 public:
  Point() {} // want "the default constructor has an empty body"
  Point(int x) : x_(x) {}

 private:
  int x_ = 0;
};
"#,
    );
}

#[test]
fn override_not_marked() {
    example(
        "override-not-marked",
        r#"
class Base {
 public:
  virtual ~Base() = default;
  virtual void run(int n);
  virtual void stop();
  void helper();
};

class Worker : public Base {
 public:
  void run(int n); // want "`run` overrides a virtual function without `override`"
  void stop() override;
  void helper();
};
"#,
    );
}

#[test]
fn copy_constructor_skips_base() {
    example(
        "copy-constructor-skips-base",
        r#"
class Base {
 public:
  Base();
  Base(const Base &other);

 private:
  int id_ = 0;
};

class Derived : public Base {
 public:
  Derived(const Derived &other) : count(other.count) {} // want "does not copy the base class `Base`"
  Derived(Derived &&other) noexcept : count(other.count) {}
  int count = 0;
};

class Good : public Base {
 public:
  Good(const Good &other) : Base(other), count(other.count) {}
  int count = 0;
};
"#,
    );
}
