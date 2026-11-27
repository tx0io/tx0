//! The rules on the shape of statements: empty and bare blocks, braces, `switch` and
//! conditions that say more than they need to.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability::{Safe, Unsafe};

#[test]
fn empty_block() {
    example(
        "empty-block",
        r#"
import java.util.Queue;

class Worker {
  static {} // want "the initializer block is empty"

  void run(boolean ready, Queue<String> queue) {
    if (ready) {} // want "the `if` block is empty"
    if (ready) {
      work();
    } else {} // want "the `else` block is empty"
    if (ready); // want "the body of this `if` is an empty statement"
    while (queue.poll() != null) {}
    for (int i = 0; i < 3; i++) {} // want "the loop block is empty"
    if (ready) { /* nothing to do yet */ }
    try {
      work();
    } finally {} // want "the `finally` block is empty"
    switch (queue.size()) {} // want "the `switch` has no cases"
    Runnable noop = () -> {};
  }

  void work() {}
}
"#,
    );
}

#[test]
fn empty_method() {
    example(
        "empty-method",
        r#"
abstract class Listener {
  void onStart() {} // want "`onStart` has an empty body and no comment saying why"
  void onStop() { /* nothing to release */ }
  abstract void onEvent();
  native void poll();
}
"#,
    );
}

#[test]
fn stray_semicolon() {
    example(
        "stray-semicolon",
        r#"
class Values {
  int a;; // want "this semicolon does nothing"

  int get() {
    return a;; // want "this semicolon does nothing"
  }
}

enum Color {
  RED, GREEN;
  int x;; // want "this semicolon does nothing"
}
"#,
    );
}

#[test]
fn stray_semicolon_fixes() {
    let text = "class A {\n  int a;;\n}\n";
    let (out, applicabilities) = fixes::fixed("stray-semicolon", text);
    assert_eq!(out, "class A {\n  int a;\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn bare_block() {
    example(
        "bare-block",
        r#"
class Scopes {
  void run() {
    int a = 1;
    { // want "this block belongs to no statement"
      int b = a + 1;
    }
    if (a > 0) {
      a--;
    }
  }
}
"#,
    );
}

#[test]
fn missing_braces() {
    example(
        "missing-braces",
        r#"
class Loops {
  int count(int[] values) {
    int n = 0;
    for (int v : values)
      n += v; // want "the body of this `for` has no braces"
    if (n > 10) return 10; // want "the body of this `if` has no braces"
    else if (n < 0) return 0; // want "the body of this `if` has no braces"
    else n++; // want "the body of this `else` has no braces"
    while (n > 5) {
      n--;
    }
    return n;
  }
}
"#,
    );
}

#[test]
fn missing_braces_fixes() {
    let text = "class A {\n  void f(int a) {\n    if (a > 0) a--;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("missing-braces", text);
    assert_eq!(out, "class A {\n  void f(int a) {\n    if (a > 0) { a--; }\n  }\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn collapsible_if() {
    example(
        "collapsible-if",
        r#"
class Access {
  void check(boolean user, boolean admin) {
    if (user) { // want "this `if` and the one inside it can be one `if` with `&&`"
      if (admin) {
        grant();
      }
    }
    if (user) {
      if (admin) {
        grant();
      } else {
        deny();
      }
    }
    if (user) {
      deny();
      if (admin) {
        grant();
      }
    }
  }

  void grant() {}
  void deny() {}
}
"#,
    );
}

#[test]
fn switch_shape() {
    example(
        "switch-shape",
        r#"
class Router {
  void route(int code, Object o) {
    switch (code) { // want "this `switch` has no `default` case"
      case 1:
        break;
      case 2:
        break;
      case 3:
        break;
    }
    switch (code) { // want "the `default` case of this `switch` is not the last"
      default:
        break;
      case 1:
        break;
      case 2:
        break;
    }
    switch (code) { // want "this `switch` has fewer than three cases"
      case 1:
        break;
      default:
        break;
    }
    switch (code) {
      case 1, 2 -> work();
      case 3 -> work();
      case 4 -> work();
      default -> work();
    }
  }

  void work() {}
}
"#,
    );
}

#[test]
fn switch_fallthrough() {
    example(
        "switch-fallthrough",
        r#"
class Router {
  int route(int code) {
    int n = 0;
    switch (code) {
      case 1:
        n++;
      case 2: // want "the case before this one runs on into it"
        n++;
        break;
      case 3:
        n--;
        // falls through
      case 4:
      case 5:
        return n;
      default:
        n = 0;
    }
    return n;
  }
}
"#,
    );
}

#[test]
fn negated_equality() {
    example(
        "not-of-equality",
        r#"
class Compare {
  boolean differ(int a, int b, double x, double y) {
    boolean c = !(a == b); // want "`!(... == ...)` can be written with `!=`"
    boolean d = !(a != b); // want "`!(... != ...)` can be written with `==`"
    boolean e = !(x < y);
    return c && d && e;
  }
}
"#,
    );
}

#[test]
fn negated_equality_fixes() {
    let text = "class A {\n  boolean f(int a, int b) {\n    return !(a == b);\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("not-of-equality", text);
    assert_eq!(out, "class A {\n  boolean f(int a, int b) {\n    return a != b;\n  }\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn boolean_return_if() {
    example(
        "boolean-return-if",
        r#"
class Checks {
  boolean valid(int a) {
    if (a > 0) { // want "this `if` returns true and false; `return a > 0;` says the same"
      return true;
    } else {
      return false;
    }
  }

  boolean empty(String s) {
    if (s.length() > 0) // want "this `if` returns false and true; `return !(s.length() > 0);` says the same"
      return false;
    return true;
  }

  boolean mixed(int a) {
    if (a > 0) {
      return true;
    }
    return a < -10;
  }
}
"#,
    );
}

#[test]
fn boolean_return_if_fixes() {
    let text = "class A {\n  boolean f(int a) {\n    if (a > 0) {\n      return true;\n    }\n    return false;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("boolean-return-if", text);
    assert_eq!(out, "class A {\n  boolean f(int a) {\n    return a > 0;\n  }\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn return_fresh_local() {
    example(
        "return-fresh-local",
        r#"
class Factory {
  String make(int n) {
    String result = "item" + n; // want "`result` is only declared to be returned on the next line"
    return result;
  }

  RuntimeException fail(String why) {
    RuntimeException error = new IllegalStateException(why); // want "`error` is only declared to be thrown on the next line"
    throw error;
  }

  int twice(int n) {
    int doubled = n * 2;
    log(doubled);
    return doubled;
  }

  void log(int n) {}
}
"#,
    );
}

#[test]
fn return_fresh_local_fixes() {
    let text = "class A {\n  int f() {\n    int x = 1 + 2;\n    return x;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("return-fresh-local", text);
    assert_eq!(out, "class A {\n  int f() {\n    return 1 + 2;\n  }\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
