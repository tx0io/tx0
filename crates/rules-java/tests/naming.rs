//! The rules on names: conventions with configurable patterns, and names that mislead.

mod common;

use common::example;

#[test]
fn method_naming() {
    example(
        "method-naming",
        r#"
class Parser {
  void parseValue() {}
  void Parse() {} // want "the method name `Parse` does not match `[a-z][a-zA-Z0-9]*`"
  void parse_all() {} // want "the method name `parse_all` does not match"

  @Override
  public String toString() {
    return "";
  }
}
"#,
    );
}

#[test]
fn type_naming() {
    example(
        "type-naming",
        r#"
class Parser {}
class parser_state {} // want "the type name `parser_state` does not match `[A-Z][a-zA-Z0-9]*`"
interface Visitor {}
enum color { RED } // want "the type name `color` does not match"
record Point(int x, int y) {}
"#,
    );
}

#[test]
fn constant_naming() {
    example(
        "constant-naming",
        r#"
import java.util.List;

class Limits {
  static final int MAX_SIZE = 10;
  static final String defaultName = "x"; // want "the constant name `defaultName` does not match"
  private static final long serialVersionUID = 1L;
  static final List<String> names = List.of();
  final int size = 3;
}

interface Codes {
  int okCode = 200; // want "the constant name `okCode` does not match"
  int NOT_FOUND = 404;
}
"#,
    );
}

#[test]
fn field_naming() {
    example(
        "field-naming",
        r#"
class Account {
  private String owner;
  private long Balance; // want "the field name `Balance` does not match `[a-z][a-zA-Z0-9]*`"
  static int instance_count; // want "the field name `instance_count` does not match"
  static final int LIMIT = 3;
  private static final Object LOCK = new Object();
}
"#,
    );
}

#[test]
fn local_naming() {
    example(
        "local-naming",
        r#"
import java.util.List;

class Sums {
  int sum(List<Integer> Values) { // want "the local name `Values` does not match"
    int total = 0;
    for (int Item : Values) { // want "the local name `Item` does not match"
      total += Item;
    }
    int RESULT = total; // want "the local name `RESULT` does not match"
    Values.forEach(v -> {});
    return RESULT;
  }
}
"#,
    );
}

#[test]
fn type_parameter_naming() {
    example(
        "type-parameter-naming",
        r#"
import java.util.Map;

class Cache<K, V> {
  <T1> T1 first(T1 a) {
    return a;
  }

  <Value> Value get(Value v) { // want "the type parameter name `Value` does not match `[A-Z][A-Z0-9]*`"
    return v;
  }
}
"#,
    );
}

#[test]
fn package_naming() {
    example(
        "package-naming",
        r#"
package com.Example.util; // want "the package name `com.Example.util` does not match"

class A {}
"#,
    );
    example("package-naming", "\npackage com.example.util_v2;\n\nclass A {}\n");
}

#[test]
fn method_named_like_class() {
    example(
        "method-named-like-class",
        r#"
class Account {
  private int balance;

  public void Account() { // want "`Account` is a method, not a constructor, since it declares a return type"
    balance = 100;
  }

  Account(int start) {
    balance = start;
  }
}
"#,
    );
}

#[test]
fn names_differ_by_case() {
    example(
        "names-differ-by-case",
        r#"
class Link {
  private String URL; // want "the field `URL` differs from the method `url` only in case"
  private String name;
  private Link link;

  String url() {
    return URL;
  }

  String name() {
    return name;
  }
}
"#,
    );
}

#[test]
fn keyword_as_name() {
    example(
        "contextual-keyword-name",
        r#"
class Records {
  int record; // want "`record` is a keyword in parts of the language"

  void yield() {} // want "`yield` is a keyword"

  void read() {
    var value = 1;
    int var = value; // want "`var` is a keyword"
  }
}
"#,
    );
}

#[test]
fn exception_name_mismatch() {
    example(
        "exception-name-mismatch",
        r#"
class ParseException { // want "`ParseException` is named like an exception but does not extend `Throwable`"
  String message;
}

class ConfigException extends RuntimeException {}

class Parser {}
"#,
    );
}
