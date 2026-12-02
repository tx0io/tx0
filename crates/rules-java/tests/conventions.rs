//! The rules on conventions: modifiers, imports and unused declarations.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability::Unsafe;

#[test]
fn modifier_order() {
    example(
        "modifier-order",
        r#"
class Config {
  static public final int LIMIT = 3; // want "`static public final` is usually written `public static final`"
  public static final int MAX = 4;
  final static String NAME = "x"; // want "`final static` is usually written `static final`"
  public @Deprecated static int legacy;
  synchronized public void run() {} // want "`synchronized public` is usually written `public synchronized`"
}
"#,
    );
}

#[test]
fn modifier_order_fixes() {
    let text = "class A {\n  static public final int X = 1;\n}\n";
    let (out, applicabilities) = fixes::fixed("modifier-order", text);
    assert_eq!(out, "class A {\n  public static final int X = 1;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn redundant_modifier() {
    example(
        "implied-modifier",
        r#"
interface Shape {
  public static final int SIDES = 0; // want "`public static final` are redundant here: interface fields are public, static and final"
  public abstract int area(); // want "`public abstract` are redundant here: interface methods are public and abstract unless they have a body"
  default int twice() {
    return 2 * area();
  }
}

class Outer {
  static enum Kind { A } // want "`static` is redundant here: nested interfaces, enums and records are static"
  static class Inner {}
  private final void helper() {} // want "`final` is redundant here: private methods are never overridden"
}

enum Color {
  RED;
  private Color() {} // want "`private` is redundant here: enum constructors are private"
}

final record Point(int x) {} // want "`final` is redundant here: records are final"
"#,
    );
}

#[test]
fn redundant_modifier_fixes() {
    let text = "interface A {\n  public void run();\n}\n";
    let (out, applicabilities) = fixes::fixed("implied-modifier", text);
    assert_eq!(out, "interface A {\n  void run();\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn unused_import() {
    example(
        "unused-import",
        r#"
import java.util.List;
import java.util.Map; // want "`java.util.Map` is imported but not used"
import java.util.Set;
import java.util.concurrent.*;
import static java.lang.Math.max;
import static java.lang.Math.min; // want "`java.lang.Math.min` is imported but not used"

/** Keeps a {@link Set} of names. */
class Names {
  List<String> names;
  int top(int a, int b) {
    return max(a, b);
  }
}
"#,
    );
}

#[test]
fn unused_import_with_an_empty_name_does_not_panic() {
    // What a buffer holds while someone types an import: the name after the dot is missing.
    let text = "import a.;\n/** doc */\nclass A {}\n";
    let pack = tx0_java_rules::pack_with(Vec::new());
    let rule = common::rule("unused-import");
    let _ = tx0_rule::testing::run(&pack, rule.as_ref(), text);
}

#[test]
fn unused_import_fixes() {
    let text = "import java.util.List;\nimport java.util.Map;\n\nclass A {\n  List<String> a;\n}\n";
    let (out, applicabilities) = fixes::fixed("unused-import", text);
    assert_eq!(out, "import java.util.List;\n\nclass A {\n  List<String> a;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn needless_import() {
    example(
        "needless-import",
        r#"
package com.example.shop;

import java.lang.String; // want "the import of `java.lang.String` is not needed: classes of `java.lang` are visible in every file"
import java.lang.reflect.Method;
import java.util.List;
import java.util.List; // want "the import of `java.util.List` is not needed: it repeats an earlier import"
import com.example.shop.Cart; // want "the import of `com.example.shop.Cart` is not needed: the class is in the file's own package"
import com.example.shop.model.Item;

class Checkout {
  String name;
  Method method;
  List<Item> items;
  Cart cart;
}
"#,
    );
    let text = "import java.util.List;\nimport java.util.List;\nclass A {\n  List<String> l;\n}\n";
    let after = "import java.util.List;\nclass A {\n  List<String> l;\n}\n";
    assert_eq!(fixes::fixed("needless-import", text), (after.to_owned(), vec![Unsafe]));
}

#[test]
fn wildcard_import() {
    example(
        "import-on-demand",
        r#"
import java.util.*; // want "everything in `java.util` is imported with `*`"
import java.io.File;
import static org.junit.Assert.*; // want "everything in `org.junit.Assert` is imported"

class A {
  List<File> files;
}
"#,
    );
}

#[test]
fn internal_api_import() {
    example(
        "internal-api-import",
        r#"
package com.example;

import sun.misc.Unsafe; // want "`sun.misc.Unsafe` is an internal class of the JDK"
import com.sun.net.httpserver.HttpServer;
import com.sun.org.apache.xerces.internal.parsers.DOMParser; // want "is an internal class of the JDK"

class Low {
  Unsafe unsafe;
  HttpServer server;
  DOMParser parser;
}
"#,
    );
}

#[test]
fn unused_private_field() {
    example(
        "dead-private-field",
        r#"
import java.util.concurrent.atomic.AtomicIntegerFieldUpdater;

class Counter {
  private static final long serialVersionUID = 1L;
  private int count;
  private int stale; // want "the private field `stale` is never used"
  private volatile int pending;
  @Deprecated
  private int framework;
  int visible;

  private static final AtomicIntegerFieldUpdater<Counter> PENDING =
      AtomicIntegerFieldUpdater.newUpdater(Counter.class, "pending");

  int next() {
    return ++count + PENDING.get(this);
  }
}
"#,
    );
}

#[test]
fn unused_private_method() {
    example(
        "uncalled-private-method",
        r#"
import java.io.ObjectInputStream;
import java.util.List;

class Parser {
  List<String> parse(List<String> lines) {
    lines.forEach(this::check);
    return lines;
  }

  private void check(String line) {}

  private void legacy() {} // want "the private method `legacy` is never called"

  private void readObject(ObjectInputStream in) {}

  @Deprecated
  private void annotated() {}
}
"#,
    );
}

#[test]
fn unused_private_type() {
    example(
        "dead-private-type",
        r#"
class Outer {
  private static class Used {}
  private static class Forgotten {} // want "the private type `Forgotten` is never used"
  private enum Mode { ON } // want "the private type `Mode` is never used"
  static class Visible {}

  Used make() {
    return new Used();
  }
}
"#,
    );
}

#[test]
fn unused_local_variable() {
    example(
        "unused-variable",
        r#"
import java.util.List;

class Totals {
  int sum(List<Integer> values) {
    int total = 0;
    int count = values.size(); // want "the local variable `count` is never used"
    for (int value : values) {
      total += value;
    }
    for (Integer ignored : values) {
      total++;
    }
    Runnable r = () -> { // want "the local variable `r` is never used"
      int inner = 1; // want "the local variable `inner` is never used"
    };
    return total;
  }
}
"#,
    );
}

#[test]
fn unused_private_parameter() {
    example(
        "ignored-private-parameter",
        r#"
import java.util.List;

class Report {
  void print(List<String> lines) {
    lines.forEach(this::handle);
    format("x", 2);
  }

  private void handle(String line) {}

  private String format(String text, int width) { // want "the parameter `width` of the private method `format` is never used"
    return text;
  }

  void open(int unusedButPublic) {}
}
"#,
    );
}

#[test]
fn unused_label() {
    example(
        "label-never-targeted",
        r#"
class Scan {
  void scan(int[][] rows) {
    outer:
    for (int[] row : rows) {
      for (int v : row) {
        if (v < 0) {
          break outer;
        }
      }
    }
    loop: // want "the label `loop` is never used"
    for (int[] row : rows) {
      if (row.length == 0) {
        continue;
      }
    }
  }
}
"#,
    );
}

#[test]
fn unused_label_fixes() {
    let text = "class A {\n  void f() {\n    loop: while (true) { break; }\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("label-never-targeted", text);
    assert_eq!(out, "class A {\n  void f() {\n    while (true) { break; }\n  }\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
