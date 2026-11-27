//! The rules on the size and complexity of code, run with small limits so that the
//! examples stay short.

mod common;

use tx0_config::{ParamValue, RuleInfo};
use tx0_java_rules::pack_with;
use tx0_rule::testing::{check_example, check_variants};
use tx0_rule::{Context, Rule};

/// A rule with other defaults for its parameters.
struct WithParams {
    inner: Box<dyn Rule>,
    info: RuleInfo,
}

impl Rule for WithParams {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn check(&self, cx: &mut Context<'_>) {
        self.inner.check(cx);
    }
}

/// Checks a rule on an annotated example with the given parameters, and on variants that
/// keep the lines of code as they are.
fn example_with(name: &str, params: &[(&str, i64)], text: &str) {
    let tree = tx0_java::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Java: {:?}", tree.errors());
    let inner = common::rule(name);
    let mut info = inner.info().clone();
    for (key, value) in params {
        let param = info.params.iter_mut().find(|p| p.name == *key).expect("the rule has the parameter");
        param.default = ParamValue::Integer(*value);
    }
    let rule = WithParams { inner, info };
    let pack = pack_with(Vec::new());
    check_example(&pack, &rule, text);
    check_variants(
        &pack,
        &rule,
        text,
        &[("lines before", |t| format!("\n\n\n{t}")), ("blank lines", |t| t.replace("\n\n", "\n\n\n"))],
    );
}

#[test]
fn long_method() {
    example_with(
        "long-method",
        &[("max-lines", 4)],
        r#"
class Report {
  void print(int a) { // want "`print` has 5 lines of code, more than 4"
    int b = a + 1;
    // a comment does not count

    int c = b + 1;
    System.out.println(c);
  }

  void brief(int a) {
    System.out.println(a);
  }
}
"#,
    );
}

#[test]
fn too_many_parameters() {
    example_with(
        "long-parameter-list",
        &[("max", 3)],
        r#"
class Shapes {
  Shapes(int a, int b, int c, int d) {} // want "`Shapes` has 4 parameters, more than 3"

  void box(int x, int y, int w, int h) {} // want "`box` has 4 parameters, more than 3"

  void point(int x, int y) {}

  @Override
  public boolean equals(Object o) {
    return false;
  }
}

record Rect(int x, int y, int w, int h) {
  Rect(int x, int y, int w, int h) {
    this.x = x;
    this.y = y;
    this.w = w;
    this.h = h;
  }
}
"#,
    );
}

#[test]
fn deep_nesting() {
    example_with(
        "deep-nesting",
        &[("max-depth", 2)],
        r#"
class Walker {
  void walk(int[][] grid) {
    for (int[] row : grid) {
      for (int cell : row) {
        if (cell > 0) { // want "this `if` is nested 3 levels deep, more than 2"
          while (cell > 1) {
            cell--;
          }
        }
      }
    }
  }

  void chain(int a) {
    if (a == 1) {
      a++;
    } else if (a == 2) {
      if (a > 0) {
        a--;
      }
    } else if (a == 3) {
      a++;
    }
  }
}
"#,
    );
}

#[test]
fn cyclomatic_complexity() {
    example_with(
        "cyclomatic-complexity",
        &[("max", 4)],
        r#"
class Grade {
  String grade(int score, boolean bonus) { // want "`grade` has a cyclomatic complexity of 6, more than 4"
    if (score > 90 || bonus) {
      return "A";
    }
    for (int i = 0; i < score; i++) {
      score -= i > 3 ? 1 : 0;
    }
    switch (score) {
      case 1:
        return "B";
      default:
        return "C";
    }
  }

  int simple(int a) {
    return a > 0 ? a : -a;
  }

  Runnable outer() {
    return new Runnable() {
      public void run() {
        if (true) {}
      }
    };
  }
}
"#,
    );
}

#[test]
fn nesting_weighted_complexity() {
    example_with(
        "nesting-weighted-complexity",
        &[("max", 6)],
        r#"
class Search {
  int find(int[][] rows, int key) { // want "`find` has a nesting-weighted complexity of 7, more than 6"
    for (int[] row : rows) {
      for (int value : row) {
        if (value == key && key > 0) {
          return value;
        }
      }
    }
    return -1;
  }

  int flat(int a, int b) {
    if (a > 0) {
      return 1;
    } else if (b > 0) {
      return 2;
    } else {
      return 3;
    }
  }
}
"#,
    );
}

#[test]
fn long_boolean_expression() {
    example_with(
        "long-boolean-expression",
        &[("max", 2)],
        r#"
class Gate {
  boolean open(boolean a, boolean b, boolean c, boolean d) {
    boolean x = a && b || c && d; // want "this condition has 3 `&&` and `||` operators, more than 2"
    boolean y = a && (b || c);
    boolean z = (a || b) && (c || d); // want "this condition has 3"
    return x && f(a && b && c);
  }

  boolean f(boolean v) {
    return v;
  }
}
"#,
    );
}

#[test]
fn too_many_returns() {
    example_with(
        "return-count",
        &[("max", 2)],
        r#"
import java.util.function.IntUnaryOperator;

class Sign {
  int sign(int a) { // want "`sign` has 3 `return` statements, more than 2"
    if (a > 0) {
      return 1;
    }
    if (a < 0) {
      return -1;
    }
    return 0;
  }

  IntUnaryOperator op() {
    return x -> {
      if (x > 0) {
        return 1;
      }
      return 0;
    };
  }
}
"#,
    );
}

#[test]
fn long_file() {
    example_with(
        "long-file",
        &[("max-lines", 4)],
        r#"
package shapes;

class Square { // want "this file has 5 lines of code, more than 4"
  int side;
  int area() { return side * side; }
}
"#,
    );
}

#[test]
fn too_many_fields() {
    example_with(
        "field-count",
        &[("max", 2)],
        r#"
class Account { // want "`Account` declares 3 fields, more than 2"
  static final int LIMIT = 10;
  private String owner;
  private long balance, overdraft;
}

class Small {
  int a;
  int b;
}
"#,
    );
}

#[test]
fn too_many_methods() {
    example_with(
        "method-count",
        &[("max", 2)],
        r#"
interface Shape { // want "`Shape` declares 3 methods, more than 2"
  int area();
  int perimeter();
  String name();
}

class Point {
  Point() {}
  int x() { return 0; }
  int y() { return 0; }
}
"#,
    );
}

#[test]
fn long_lambda() {
    example_with(
        "long-lambda",
        &[("max-lines", 2)],
        r#"
import java.util.List;

class Jobs {
  void run(List<Integer> items) {
    items.forEach(item -> { // want "this lambda has 4 lines of code, more than 2"
      int doubled = item * 2;
      System.out.println(doubled);
    });
    items.forEach(item -> System.out.println(item));
  }
}
"#,
    );
}

#[test]
fn long_anonymous_class() {
    example_with(
        "long-anonymous-class",
        &[("max-lines", 3)],
        r#"
class Tasks {
  Runnable task() {
    return new Runnable() { // want "this anonymous class has 6 lines of code, more than 3"
      public void run() {
        int a = 1;
        System.out.println(a);
      }
    };
  }
}
"#,
    );
}

#[test]
fn long_case() {
    example_with(
        "long-case",
        &[("max-lines", 2)],
        r#"
class Router {
  void route(int code) {
    switch (code) {
      case 1: // want "this case has 3 lines of code, more than 2"
        System.out.println("one");
        System.out.println("uno");
        break;
      case 2:
        break;
      default:
        System.out.println("other");
    }
  }
}
"#,
    );
}

#[test]
fn class_fan_out() {
    example_with(
        "class-fan-out",
        &[("max", 2)],
        r#"
import java.util.List;
import java.util.Map;
import java.util.Set;

class Registry<T> { // want "`Registry` refers to 3 other types, more than 2"
  List<String> names;
  Map<String, T> items;
  Set<Registry<T>> children;
}

class Plain {
  List<String> names;
}
"#,
    );
}

#[test]
fn long_line() {
    example_with(
        "long-line",
        &[("max-length", 40)],
        r#"
import java.util.concurrent.ConcurrentHashMap;

class Lines {
  // see https://docs.oracle.com/javase/specs/jls/se21/html/index.html
  int veryLongFieldNameForTheSakeOfIt = 1234567; // want "this line has 101 characters, more than 40"
  int brief = 1;
}
"#,
    );
}

#[test]
fn nested_conditional() {
    common::example(
        "nested-conditional",
        r#"
class Sign {
  int sign(int a) {
    int s = a > 0 ? 1 : (a < 0 ? -1 : 0); // want "this conditional expression is nested in another one"
    int t = a > 0 ? 1 : 0;
    return s + t;
  }
}
"#,
    );
}

#[test]
fn nested_switch() {
    common::example(
        "nested-switch",
        r#"
class Router {
  void route(int a, int b) {
    switch (a) {
      case 1:
        switch (b) { // want "this `switch` is nested inside another `switch`"
          case 2:
            break;
        }
        break;
      default:
        Runnable r = () -> {
          switch (b) {
            default:
          }
        };
    }
  }
}
"#,
    );
}

#[test]
fn nested_try() {
    common::example(
        "nested-try",
        r#"
class Files {
  void copy() {
    try {
      try { // want "this `try` is nested in the block of another `try`"
        read();
      } catch (RuntimeException e) {
        log(e);
      }
      try {
        read();
      } finally {
        close();
      }
    } catch (Exception e) {
      try {
        log(e);
      } catch (RuntimeException again) {
        close();
      }
    }
  }

  void read() {}
  void close() {}
  void log(Exception e) {}
}
"#,
    );
}

#[test]
fn many_loop_jumps() {
    example_with(
        "many-loop-jumps",
        &[("max", 1)],
        r#"
class Scan {
  void scan(int[] values) {
    for (int v : values) { // want "this loop has 2 `break` and `continue` statements, more than 1"
      if (v < 0) {
        continue;
      }
      switch (v) {
        case 0:
          break;
        default:
      }
      if (v > 100) {
        break;
      }
    }
    outer:
    while (true) { // want "this loop has 2 `break` and `continue` statements"
      for (int v : values) {
        if (v == 0) {
          break outer;
        }
      }
      break;
    }
  }
}
"#,
    );
}
