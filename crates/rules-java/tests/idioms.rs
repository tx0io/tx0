//! The rules on idioms: strings, collections, lambdas, literals and declarations that
//! have a simpler or safer form.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability::{Safe, Unsafe};

#[test]
fn string_to_string() {
    example(
        "string-to-string",
        r#"
class Names {
  String show(String name, Object other) {
    String a = name.toString(); // want "`toString()` is called on a `String`"
    String b = other.toString();
    return a + b;
  }
}
"#,
    );
}

#[test]
fn string_to_string_fixes() {
    let text = "class A {\n  String f(String s) {\n    return s.toString();\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("string-to-string", text);
    assert_eq!(out, "class A {\n  String f(String s) {\n    return s;\n  }\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn string_concat_in_loop() {
    example(
        "quadratic-string-building",
        r#"
import java.util.List;

class Csv {
  String join(List<String> cells) {
    String line = "";
    for (String cell : cells) {
      line += cell + ","; // want "`line` is extended with `+=` on every turn of the loop"
    }
    for (String cell : cells) {
      String one = "";
      one += cell;
    }
    return line;
  }
}
"#,
    );
}

#[test]
fn concat_in_append() {
    example(
        "concat-in-append",
        r#"
class Report {
  String render(int count, String name) {
    StringBuilder out = new StringBuilder();
    out.append("count=" + count); // want "this string is built with `+` before it is appended"
    out.append("name=").append(name);
    out.append("a" + "b");
    return out.toString();
  }
}
"#,
    );
}

#[test]
fn legacy_synchronized_class() {
    example(
        "legacy-synchronized-class",
        r#"
import java.util.Hashtable;
import java.util.Vector;

class Old {
  Vector<String> names = new Vector<>(); // want "`Vector` locks on every call"
  Hashtable<String, Integer> ids = new Hashtable<>(); // want "`Hashtable` locks on every call"
  StringBuffer text = new StringBuffer(); // want "`StringBuffer` locks on every call"
  StringBuilder fine = new StringBuilder();
}
"#,
    );
}

#[test]
fn process_exit() {
    example(
        "process-exit",
        r#"
class App {
  public static void main(String[] args) {
    System.exit(run() ? 0 : 1);
  }

  static boolean run() {
    if (Boolean.getBoolean("fail")) {
      System.exit(2); // want "this call stops the whole virtual machine"
    }
    Runtime.getRuntime().halt(3); // want "this call stops the whole virtual machine"
    return true;
  }
}
"#,
    );
}

#[test]
fn explicit_gc() {
    example(
        "explicit-gc",
        r#"
class Memory {
  void clean() {
    System.gc(); // want "a garbage collection is forced here"
    Runtime.getRuntime().gc(); // want "a garbage collection is forced here"
  }
}
"#,
    );
}

#[test]
fn console_output() {
    example(
        "console-output",
        r#"
class Service {
  public static void main(String[] args) {
    System.out.println("starting");
  }

  void handle(String request) {
    System.out.println("got " + request); // want "this writes to `System.out` directly"
    System.err.printf("%s%n", request); // want "this writes to `System.err` directly"
  }
}
"#,
    );
}

#[test]
fn magic_number() {
    example(
        "inline-numeric-literal",
        r#"
class Billing {
  static final int DAYS = 30;
  private static final double RATE = 0.15;

  double total(double amount, int days) {
    double fee = amount * 0.15; // want "the number `0.15` is written inline"
    int weeks = days / 7; // want "the number `7` is written inline"
    int[] slots = new int[24];
    int half = days / 2;
    return fee + weeks + half + slots.length - 1;
  }

  @Override
  public int hashCode() {
    return 31 * DAYS + 17;
  }
}
"#,
    );
}

#[test]
fn repeated_string_literal() {
    example(
        "repeated-string-literal",
        r#"
import java.util.Map;

class Headers {
  void fill(Map<String, String> headers) {
    headers.put("content-type", "text/plain"); // want "the string `content-type` occurs 3 times in this file"
    headers.remove("content-type");
    headers.get("content-type");
    headers.put("accept", "text/plain");
  }
}
"#,
    );
}

#[test]
fn hardcoded_ip_address() {
    example(
        "hardcoded-ip-address",
        r#"
class Servers {
  String primary = "10.0.12.7"; // want "the address `10.0.12.7` is written in the code"
  String withPort = "172.16.0.4:9200"; // want "the address `172.16.0.4:9200`"
  String local = "127.0.0.1";
  String any = "0.0.0.0";
  String version = "1.2.3";
  String docs = "192.0.2.10";
}
"#,
    );
}

#[test]
fn task_comment() {
    example(
        "task-comment",
        r#"
class Parser {
  // TODO: handle escapes // want "`TODO` marks work left to do"
  void parse() {
    /* FIXME(ana) this drops the last token */ // want "`FIXME` marks work left to do"
    int todos = 0;
  }
}
"#,
    );
}

#[test]
fn commented_out_code() {
    example(
        "code-in-comment",
        r#"
class Cache {
  void evict() {
    // cache.clear(); // want "this comment holds code that was switched off"
    // We keep the entries until the next refresh.
    refresh();
  }

  void refresh() {}
}
"#,
    );
}

#[test]
fn float_increment() {
    example(
        "float-increment",
        r#"
class Counter {
  void count() {
    float f = 0;
    f++; // want "`++` is applied to a floating-point value"
    double d = 1.5;
    --d; // want "`--` is applied to a floating-point value"
    int i = 0;
    i++;
  }
}
"#,
    );
}

#[test]
fn loop_inequality() {
    example(
        "loop-inequality",
        r#"
class Loops {
  void run(int n, int[] values) {
    for (int i = 0; i != n; i++) { // want "this loop ends only when its counter equals the bound exactly"
      values[i] = 0;
    }
    for (int i = 0; i < n; i++) {
      values[i] = 1;
    }
  }
}
"#,
    );
}

#[test]
fn for_as_while() {
    example(
        "for-as-while",
        r#"
class Loops {
  void run(java.util.Iterator<String> it) {
    for (; it.hasNext(); ) { // want "this `for` loop only has a condition"
      it.next();
    }
    for (;;) {
      break;
    }
  }
}
"#,
    );
}

#[test]
fn for_as_while_fixes() {
    let text = "class A {\n  void f(boolean b) {\n    for (; b; ) {\n      b = false;\n    }\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("for-as-while", text);
    assert_eq!(out, "class A {\n  void f(boolean b) {\n    while (b) {\n      b = false;\n    }\n  }\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn lambda_block_body() {
    example(
        "lambda-block-body",
        r#"
import java.util.List;
import java.util.function.Function;

class Mapping {
  void run(List<String> names) {
    Function<String, Integer> length = s -> { return s.length(); }; // want "this lambda body can be the expression alone"
    names.forEach(n -> { System.out.println(n); }); // want "this lambda body can be the expression alone"
    names.forEach(n -> {
      String upper = n.toUpperCase();
      System.out.println(upper);
    });
  }
}
"#,
    );
}

#[test]
fn lambda_block_body_fixes() {
    let text = "class A {\n  java.util.function.IntUnaryOperator f = x -> { return x + 1; };\n}\n";
    let (out, applicabilities) = fixes::fixed("lambda-block-body", text);
    assert_eq!(out, "class A {\n  java.util.function.IntUnaryOperator f = x -> x + 1;\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn lambda_param_parens() {
    example(
        "lambda-param-parens",
        r#"
import java.util.function.BiFunction;
import java.util.function.Function;

class Mapping {
  Function<String, Integer> a = (s) -> s.length(); // want "`(s)` needs no parentheses"
  Function<String, Integer> b = s -> s.length();
  Function<String, Integer> c = (String s) -> s.length();
  BiFunction<String, String, String> d = (x, y) -> x + y;
}
"#,
    );
}

#[test]
fn class_literal_is_instance() {
    example(
        "class-literal-is-instance",
        r#"
class Checks {
  boolean check(Object value) {
    return String.class.isInstance(value); // want "`String.class.isInstance(...)` can be written with `instanceof`"
  }

  boolean dynamic(Class<?> type, Object value) {
    return type.isInstance(value);
  }
}
"#,
    );
}

#[test]
fn class_literal_is_instance_fixes() {
    let text = "class A {\n  boolean f(Object o) {\n    return String.class.isInstance(o);\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("class-literal-is-instance", text);
    assert_eq!(out, "class A {\n  boolean f(Object o) {\n    return o instanceof String;\n  }\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn null_check_before_instanceof() {
    example(
        "instanceof-covers-null",
        r#"
class Checks {
  boolean check(Object value, boolean ready) {
    boolean a = value != null && value instanceof String; // want "`value != null` is implied by the `instanceof` test after it"
    boolean b = ready && value != null && value instanceof Integer; // want "`value != null` is implied"
    boolean c = value != null && ready;
    return a || b || c;
  }
}
"#,
    );
}

#[test]
fn null_check_before_instanceof_fixes() {
    let text = "class A {\n  boolean f(Object o) {\n    return o != null && o instanceof String;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("instanceof-covers-null", text);
    assert_eq!(out, "class A {\n  boolean f(Object o) {\n    return o instanceof String;\n  }\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn regex_replace_literal() {
    example(
        "regex-replace-literal",
        r#"
class Slugs {
  String slug(String title) {
    String a = title.replaceAll("-", "_"); // want "`replaceAll` with a plain pattern can be `replace`"
    String b = title.replaceAll("\\s+", "-");
    String c = title.replaceAll("x", "$0");
    return a + b + c;
  }
}
"#,
    );
}

#[test]
fn regex_replace_literal_fixes() {
    let text = "class A {\n  String f(String s) {\n    return s.replaceAll(\"ab\", \"c\");\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("regex-replace-literal", text);
    assert_eq!(out, "class A {\n  String f(String s) {\n    return s.replace(\"ab\", \"c\");\n  }\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn key_set_lookup() {
    example(
        "key-set-lookup",
        r#"
import java.util.Map;

class Totals {
  int sum(Map<String, Integer> counts, Map<String, Integer> other) {
    int total = 0;
    for (String key : counts.keySet()) { // want "each value of this map is looked up again inside the loop"
      total += counts.get(key);
    }
    for (String key : counts.keySet()) {
      total += other.get(key);
    }
    return total;
  }
}
"#,
    );
}

#[test]
fn raw_type() {
    example(
        "generic-without-arguments",
        r#"
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

class Store {
  List names = new ArrayList<String>(); // want "`List` is used without type arguments"
  Map<String, List<String>> index;

  boolean check(Object o) {
    return o instanceof List;
  }

  Class<?> type() {
    return List.class;
  }
}
"#,
    );
}

#[test]
fn optional_parameter() {
    example(
        "optional-in-signature",
        r#"
import java.util.Optional;

class Search {
  void find(String query, Optional<Integer> limit) {} // want "this parameter is an `Optional`"

  Optional<String> first(String query) {
    return Optional.empty();
  }
}
"#,
    );
}

#[test]
fn constant_interface() {
    example(
        "constant-interface",
        r#"
interface Limits { // want "`Limits` declares only constants"
  int MAX = 10;
  int MIN = 0;
}

interface Shape {
  int SIDES = 0;
  int area();
}
"#,
    );
}

#[test]
fn raw_empty_collection() {
    example(
        "raw-empty-collection",
        r#"
import java.util.Collections;
import java.util.List;

class Defaults {
  List<String> names = Collections.EMPTY_LIST; // want "`Collections.EMPTY_LIST` has a raw type"
  List<String> typed = Collections.emptyList();
}
"#,
    );
}

#[test]
fn raw_empty_collection_fixes() {
    let text = "import java.util.*;\nclass A {\n  Map<String, String> m = Collections.EMPTY_MAP;\n}\n";
    let (out, applicabilities) = fixes::fixed("raw-empty-collection", text);
    assert_eq!(out, "import java.util.*;\nclass A {\n  Map<String, String> m = Collections.emptyMap();\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn default_value_initializer() {
    example(
        "default-value-initializer",
        r#"
class Counter {
  private int count = 0; // want "`count` is initialized to `0`, its default value"
  private boolean done = false; // want "`done` is initialized to `false`"
  private String name = null; // want "`name` is initialized to `null`"
  private final int limit = 0;
  private int start = 1;
  private double rate = 0.0; // want "`rate` is initialized to `0.0`"
}
"#,
    );
}

#[test]
fn default_value_initializer_fixes() {
    let text = "class A {\n  int a = 0;\n}\n";
    let (out, applicabilities) = fixes::fixed("default-value-initializer", text);
    assert_eq!(out, "class A {\n  int a;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn utility_class_constructor() {
    example(
        "static-holder-instantiable",
        r#"
class Strings { // want "`Strings` has only static members but a public default constructor"
  static final String EMPTY = "";

  static boolean blank(String s) {
    return s.trim().isEmpty();
  }
}

final class Paths {
  private Paths() {}

  static String join(String a, String b) {
    return a + "/" + b;
  }
}
"#,
    );
}
