//! The rules on smells and idioms: simpler forms, needless work, logging, declarations
//! and inheritance.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability::Unsafe;

#[test]
fn size_compared_for_emptiness() {
    example(
        "size-compared-for-emptiness",
        r#"
import java.util.List;

class Checks {
  boolean check(List<String> items, String name) {
    boolean a = items.size() == 0; // want "tests for emptiness"
    boolean b = name.length() > 0; // want "tests for emptiness"
    boolean c = 0 < items.size(); // want "tests for emptiness"
    boolean d = name.equals(""); // want "tests for emptiness"
    boolean e = items.size() > 1;
    boolean f = items.isEmpty();
    return a || b || c || d || e || f;
  }
}
"#,
    );
}

#[test]
fn needless_boxing() {
    example(
        "needless-boxing",
        r#"
class Convert {
  String run(String text, int count) {
    int a = Integer.valueOf(text).intValue(); // want "creates a box only to convert its value"
    String b = Integer.valueOf(count).toString(); // want "creates a box"
    int c = Integer.parseInt(text);
    String d = Integer.toString(count);
    return a + b + c + d;
  }
}
"#,
    );
}

#[test]
fn default_charset() {
    example(
        "platform-charset",
        r#"
import java.io.FileReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

class Text {
  void read(String path, InputStream in, String text, byte[] data) throws Exception {
    FileReader a = new FileReader(path); // want "without a charset uses the platform default"
    InputStreamReader b = new InputStreamReader(in); // want "without a charset"
    byte[] c = text.getBytes(); // want "uses the platform default charset"
    String d = new String(data); // want "without a charset"
    InputStreamReader e = new InputStreamReader(in, StandardCharsets.UTF_8);
    String f = new String(text);
    char[] chars = text.toCharArray();
    String g = new String(chars);
    String h = new String(text.toCharArray());
    String i = new String(new char[] {'a'});
    byte[] j = "".getBytes();
    String k = new String(new byte[] {65}); // want "without a charset"
  }
}
"#,
    );
}

#[test]
fn jdbc_driver_load() {
    example(
        "jdbc-driver-load",
        r#"
class Db {
  void load() throws Exception {
    Class.forName("org.postgresql.Driver"); // want "JDBC 4 loads drivers by itself"
    Class.forName("com.example.Plugin");
  }
}
"#,
    );
}

#[test]
fn eager_log_message() {
    example(
        "eager-log-message",
        r#"
import org.slf4j.Logger;

class Loader {
  private Logger log;

  void load(Object items) {
    log.debug("loaded " + items); // want "built even when the level is off"
    log.debug("loaded {}", items);
    log.debug("constant" + " text");
  }
}
"#,
    );
}

#[test]
fn logger_of_other_class() {
    example(
        "logger-of-other-class",
        r#"
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class UserService {
  private static final Logger LOG = LoggerFactory.getLogger(OrderService.class); // want "named after `OrderService`"
  private static final Logger OWN = LoggerFactory.getLogger(UserService.class);

  static class Inner {
    private static final Logger INNER = LoggerFactory.getLogger(UserService.class);
  }
}

class OrderService {}
"#,
    );
}

#[test]
fn log_and_rethrow() {
    example(
        "log-and-rethrow",
        r#"
import org.slf4j.Logger;

class Worker {
  private Logger logger;

  void run() throws Exception {
    try {
      work();
    } catch (Exception e) {
      logger.error("failed", e);
      throw e; // want "logged twice"
    }
    try {
      work();
    } catch (Exception e) {
      throw e;
    }
  }

  void work() throws Exception {}
}
"#,
    );
}

#[test]
fn redundant_jump() {
    example(
        "needless-final-jump",
        r#"
class Jumps {
  void run(int[] values) {
    for (int value : values) {
      System.out.println(value);
      continue; // want "the last statement of the loop"
    }
    System.out.println("done");
    return; // want "this `return` is the last statement"
  }

  void other(boolean flag) {
    if (flag) {
      return;
    }
    System.out.println(flag);
  }
}
"#,
    );
}

#[test]
fn redundant_jump_fixes() {
    let text = "class A {\n  void f() {\n    g();\n    return;\n  }\n\n  void g() {}\n}\n";
    let (out, applicabilities) = fixes::fixed("needless-final-jump", text);
    assert_eq!(out, "class A {\n  void f() {\n    g();\n  }\n\n  void g() {}\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn if_after_closing_brace() {
    example(
        "if-after-closing-brace",
        r#"
class Retry {
  void run(boolean failed, boolean retry) {
    if (failed) {
      System.out.println("failed");
    } if (retry) { // want "an `else` may be missing"
      System.out.println("retry");
    }
    if (failed) {
      System.out.println("again");
    }
    if (retry) {
      System.out.println("fine");
    }
  }
}
"#,
    );
}

#[test]
fn dangling_else() {
    example(
        "dangling-else",
        r#"
class Branches {
  void run(boolean a, boolean b) {
    if (a)
      if (b)
        System.out.println("both");
      else // want "belongs to the inner `if`"
        System.out.println("only a");
    if (a) {
      if (b) {
        System.out.println("both");
      } else {
        System.out.println("only a");
      }
    }
  }
}
"#,
    );
}

#[test]
fn nested_assignment() {
    example(
        "embedded-assignment",
        r#"
import java.io.BufferedReader;

class Assign {
  int run(BufferedReader reader, int[] items) throws Exception {
    int count;
    int n = count = items.length; // want "used as a value"
    String line;
    while ((line = reader.readLine()) != null) {
      n++;
    }
    count = 3;
    return n + count;
  }
}
"#,
    );
}

#[test]
fn non_short_circuit_logic() {
    example(
        "non-short-circuit-logic",
        r#"
class Checks {
  boolean check(String user, boolean a, boolean b) {
    boolean x = user != null & user.isEmpty(); // want "always evaluates both sides; `&&` stops early"
    boolean y = a | user.isBlank(); // want "`||` stops early"
    boolean z = a & b;
    return x || y || z;
  }
}
"#,
    );
}

#[test]
fn no_op_arithmetic() {
    example(
        "no-op-arithmetic",
        r#"
class Math2 {
  static final int FLAG = 1 << 0;

  int run(int total, int flags) {
    int a = total * 1; // want "leaves its left operand unchanged"
    int b = flags | 0; // want "leaves its left operand unchanged"
    int c = total + 0; // want "unchanged"
    String d = "x" + 0;
    int e = total * 2;
    return a + b + c + e + d.length();
  }
}
"#,
    );
}

#[test]
fn pass_through_override() {
    common::example_where_comments_matter(
        "pass-through-override",
        r#"
class Base {
  int save(String item, int count) {
    return count;
  }

  void close() {}
}

class Child extends Base {
  @Override
  int save(String item, int count) { // want "only calls the method it overrides"
    return super.save(item, count);
  }

  @Override
  void close() {
    super.close();
    System.out.println("closed");
  }
}
"#,
    );
}

#[test]
fn static_written_from_instance() {
    example(
        "static-written-from-instance",
        r#"
class Counter {
  private static int created;
  private static final int LIMIT = 10;

  Counter() {
    created++; // want "the static field `created` is assigned from instance code"
  }

  void reset() {
    created = 0; // want "assigned from instance code"
  }

  static void clear() {
    created = 0;
  }
}
"#,
    );
}

#[test]
fn url_equality() {
    example(
        "url-equality",
        r#"
import java.net.URL;
import java.util.HashSet;
import java.util.Set;

class Links {
  boolean same(URL a, URL b) {
    Set<URL> seen = new HashSet<URL>(); // want "`URL` keys are compared by resolving host names"
    boolean text = a.toString().equals(b.toString());
    return a.equals(b); // want "`URL` compares by resolving host names"
  }
}
"#,
    );
}

#[test]
fn instance_initializer() {
    example(
        "instance-initializer",
        r#"
class Settings {
  int size;
  static int count;

  { // want "runs before every constructor"
    size = 3;
  }

  static {
    count = 1;
  }
}
"#,
    );
}

#[test]
fn c_style_array() {
    example(
        "c-style-array",
        r#"
class Arrays2 {
  int counts[]; // want "belong to the type"
  int[] fine;

  void run(String args[]) { // want "belong to the type"
    int local[] = new int[3]; // want "belong to the type"
  }
}
"#,
    );
}

#[test]
fn multiple_declarators() {
    example(
        "multiple-declarators",
        r#"
class Sizes {
  int width, height = 0; // want "a second variable"

  void run() {
    int a = 1, b = 2; // want "a second variable"
    for (int i = 0, j = 0; i < j; i++) {
      a += i;
    }
  }
}
"#,
    );
}

#[test]
fn lowercase_literal_suffix() {
    example(
        "lowercase-literal-suffix",
        r#"
class Literals {
  long a = 10l; // want "suffix of this literal is in lower case"
  long b = 10L;
  float c = 1.5f; // want "lower case"
  int d = 0xff;
}
"#,
    );
}

#[test]
fn lowercase_literal_suffix_fixes() {
    let text = "class A {\n  long a = 10l;\n}\n";
    let (out, applicabilities) = fixes::fixed("lowercase-literal-suffix", text);
    assert_eq!(out, "class A {\n  long a = 10L;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn empty_class() {
    example(
        "empty-class",
        r#"
class Placeholder {} // want "declares nothing"

class Marker extends Exception {}

@Deprecated
class Old {}

class Full {
  int value;
}
"#,
    );
}

#[test]
fn labeled_statement() {
    example(
        "labeled-statement",
        r#"
class Search {
  void find(int[][] grid) {
    outer: // want "a label for jumps across loops"
    for (int[] row : grid) {
      for (int cell : row) {
        if (cell == 0) {
          break outer;
        }
      }
    }
  }
}
"#,
    );
}

#[test]
fn public_instance_field() {
    example(
        "public-instance-field",
        r#"
class Point {
  public int x; // want "`x` can be changed by any code"
  public final int y = 0;
  public static int count;
  int z;
}
"#,
    );
}

#[test]
fn else_if_without_else() {
    example(
        "else-if-without-else",
        r#"
class Grades {
  String grade(int score) {
    String result = "";
    if (score > 90) {
      result = "A";
    } else if (score > 80) { // want "has no final `else`"
      result = "B";
    }
    if (score > 50) {
      result += "+";
    } else if (score > 40) {
      result += "-";
    } else {
      result += "?";
    }
    return result;
  }
}
"#,
    );
}

#[test]
fn negated_ternary_condition() {
    example(
        "negated-ternary-condition",
        r#"
class Pick {
  String pick(boolean done, int a, int b) {
    String x = !done ? "wait" : "finish"; // want "a negated condition"
    String y = a != b ? "differ" : "same"; // want "a negated condition"
    String z = done ? "finish" : "wait";
    return x + y + z;
  }
}
"#,
    );
}

#[test]
fn empty_string_conversion() {
    example(
        "empty-string-conversion",
        r#"
class Text {
  String run(int count) {
    String a = "" + 42; // want "adding it to"
    String b = "" + count;
    String c = "a" + 42;
    return a + b + c;
  }
}
"#,
    );
}

#[test]
fn float_literal_cast() {
    example(
        "float-literal-cast",
        r#"
class Floats {
  float a = (float) 0.5; // want "`0.5f` is the `float` itself"
  float b = 0.5f;
  float c = (float) 0.5f;
}
"#,
    );
}

#[test]
fn float_literal_cast_fixes() {
    let text = "class A {\n  float a = (float) 0.5;\n}\n";
    let (out, applicabilities) = fixes::fixed("float-literal-cast", text);
    assert_eq!(out, "class A {\n  float a = 0.5f;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn explicit_array_initializer() {
    example(
        "explicit-array-initializer",
        r#"
class Primes {
  int[] primes = new int[] {2, 3, 5}; // want "the initializer alone says the same"
  int[] more = {7, 11};
  Object values = new int[] {1};
}
"#,
    );
}

#[test]
fn explicit_array_initializer_fixes() {
    let text = "class A {\n  int[] p = new int[] {2, 3};\n}\n";
    let (out, applicabilities) = fixes::fixed("explicit-array-initializer", text);
    assert_eq!(out, "class A {\n  int[] p = {2, 3};\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn legacy_date_api() {
    example(
        "legacy-date-api",
        r#"
import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Date;

class Clock {
  void now() {
    Date a = new Date(); // want "`java.time` classes replace this one"
    Calendar b = Calendar.getInstance(); // want "replace this one"
    SimpleDateFormat c = new SimpleDateFormat("yyyy"); // want "replace this one"
    java.time.Instant d = java.time.Instant.now();
  }
}
"#,
    );
}

#[test]
fn suppressed_warnings() {
    example(
        "suppressed-warnings",
        r#"
class Raw {
  @SuppressWarnings("unchecked") // want "warnings are switched off"
  void run() {}

  @Deprecated
  void old() {}
}
"#,
    );
}

#[test]
fn thread_group_use() {
    example(
        "legacy-thread-grouping",
        r#"
class Groups {
  ThreadGroup group = new ThreadGroup("workers"); // want "largely deprecated"
  Thread worker = new Thread("worker");
}
"#,
    );
}

#[test]
fn delete_on_exit() {
    example(
        "exit-time-deletion",
        r#"
import java.io.File;

class Temp {
  void mark(File file) {
    file.deleteOnExit(); // want "keeps the path in memory"
    file.delete();
  }
}
"#,
    );
}

#[test]
fn error_subclass() {
    example(
        "error-subclass",
        r#"
class ConfigError extends Error {} // want "extends `Error`"

class ConfigException extends Exception {}
"#,
    );
}

#[test]
fn caught_monitor_state() {
    example(
        "caught-monitor-state",
        r#"
class Waiter {
  void run(Object lock) {
    try {
      lock.notify();
    } catch (IllegalMonitorStateException e) { // want "a `synchronized` block is missing"
      System.out.println(e);
    }
  }
}
"#,
    );
}

#[test]
fn instanceof_on_caught() {
    example(
        "instanceof-on-caught",
        r#"
import java.io.IOException;

class Handler {
  void run() {
    try {
      work();
    } catch (Exception e) {
      if (e instanceof IOException) { // want "a `catch` clause of that type does it"
        System.out.println("io");
      }
    }
  }

  void work() throws Exception {}
}
"#,
    );
}

#[test]
fn private_read_resolve() {
    example(
        "private-read-resolve",
        r#"
import java.io.Serializable;

class Singleton implements Serializable {
  private Object readResolve() { // want "not inherited by subclasses"
    return this;
  }
}

final class Sealed implements Serializable {
  private Object readResolve() {
    return this;
  }
}
"#,
    );
}

#[test]
fn public_finalize() {
    example(
        "public-finalize",
        r#"
class Resource {
  @Override
  public void finalize() {} // want "`finalize` is public here"
}

class Other {
  @Override
  protected void finalize() {}
}
"#,
    );
}

#[test]
fn finalize_clears_fields() {
    example(
        "pointless-finalizer-cleanup",
        r#"
class Holder {
  private Object data;

  @Override
  protected void finalize() {
    data = null; // want "clearing fields in `finalize` frees nothing sooner"
  }
}
"#,
    );
}

#[test]
fn transient_without_serialization() {
    example(
        "transient-without-serialization",
        r#"
import java.io.Serializable;

class Plain {
  private transient int cache; // want "`transient` has no effect"
}

class Stored implements Serializable {
  private transient int cache;
}
"#,
    );
}

#[test]
fn cloneable_without_clone() {
    example(
        "cloneable-without-override",
        r#"
class Sheep implements Cloneable {} // want "does not override `clone()`"

class Goat implements Cloneable {
  @Override
  public Goat clone() throws CloneNotSupportedException {
    return (Goat) super.clone();
  }
}
"#,
    );
}

#[test]
fn synchronized_read_object() {
    example(
        "synchronized-read-object",
        r#"
import java.io.ObjectInputStream;
import java.io.Serializable;

class State implements Serializable {
  private synchronized void readObject(ObjectInputStream in) throws Exception { // want "no other thread can see the object"
    in.defaultReadObject();
  }
}
"#,
    );
}

#[test]
fn mergeable_catches() {
    example(
        "mergeable-catches",
        r#"
import java.io.IOException;
import java.sql.SQLException;

class Io {
  void run() {
    try {
      work();
    } catch (IOException e) {
      fail(e);
    } catch (SQLException e) { // want "repeats an earlier one"
      fail(e);
    } catch (Exception e) {
      System.out.println(e);
    }
  }

  void work() throws Exception {}

  void fail(Exception e) {}
}
"#,
    );
}

#[test]
fn close_in_resource_block() {
    example(
        "close-in-resource-block",
        r#"
import java.io.FileInputStream;

class Reader2 {
  void read(String path) throws Exception {
    try (FileInputStream in = new FileInputStream(path)) {
      in.read();
      in.close(); // want "closing it here is redundant"
    }
  }
}
"#,
    );
}

#[test]
fn class_of_new_instance() {
    example(
        "class-of-new-instance",
        r#"
class Types {
  Class<?> kind() {
    Class<?> a = new StringBuilder().getClass(); // want "a class literal names it"
    return StringBuilder.class;
  }
}
"#,
    );
}

#[test]
fn case_folded_comparison() {
    example(
        "case-folded-comparison",
        r#"
class Names {
  boolean same(String a, String b) {
    boolean x = a.toLowerCase().equals(b.toLowerCase()); // want "`equalsIgnoreCase` compares directly"
    boolean y = a.equalsIgnoreCase(b);
    return x || y;
  }
}
"#,
    );
}

#[test]
fn string_copy_constructor() {
    example(
        "string-copy-constructor",
        r#"
class Copies {
  String copy(String name, char[] chars) {
    String a = new String(name); // want "copies a string"
    String b = new String(chars);
    return a + b;
  }
}
"#,
    );
}

#[test]
fn manual_array_copy() {
    example(
        "manual-array-copy",
        r#"
class Copy {
  void copy(int[] source, int[] target, int n) {
    for (int i = 0; i < n; i++) {
      target[i] = source[i]; // want "`System.arraycopy` does it at once"
    }
    for (int i = 0; i < n; i++) {
      target[i] = source[i] * 2;
    }
  }
}
"#,
    );
}

#[test]
fn statement_prepared_in_loop() {
    example(
        "repeated-statement-preparation",
        r#"
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.util.List;

class Batch {
  void save(Connection connection, List<String> names) throws Exception {
    for (String name : names) {
      PreparedStatement statement = connection.prepareStatement("insert into t values (?)"); // want "prepared again on every pass"
      statement.setString(1, name);
    }
  }
}
"#,
    );
}

#[test]
fn local_hides_field() {
    example(
        "local-hides-field",
        r#"
class Account {
  private int balance;

  Account(int balance) {
    this.balance = balance;
  }

  int add(int amount) {
    int balance = this.balance + amount; // want "hides the field of the same name"
    return balance;
  }
}
"#,
    );
}

#[test]
fn unused_type_parameter() {
    example(
        "idle-type-parameter",
        r#"
import java.util.List;

class Lists {
  <T> void clear(List<?> items) { // want "`T` is never used"
    items.clear();
  }

  <T> T first(List<T> items) {
    return items.get(0);
  }
}
"#,
    );
}

#[test]
fn type_parameter_hides_outer() {
    example(
        "type-parameter-hides-outer",
        r#"
class Box<T> {
  <T> T unwrap(T other) { // want "hides the type parameter of the class"
    return other;
  }

  <U> U map(U other) {
    return other;
  }
}
"#,
    );
}

#[test]
fn missing_override_annotation() {
    example(
        "missing-override-annotation",
        r#"
class Point {
  public String toString() { // want "overrides a method of `Object` without `@Override`"
    return "";
  }

  @Override
  public int hashCode() {
    return 0;
  }

  public boolean equals(Point other) {
    return false;
  }
}
"#,
    );
}

#[test]
fn stream_for_each() {
    example(
        "stream-for-each",
        r#"
import java.util.List;

class Print {
  void print(List<String> items) {
    items.stream().forEach(System.out::println); // want "without a stream"
    items.forEach(System.out::println);
  }
}
"#,
    );
}

#[test]
fn optional_of_collection() {
    example(
        "optional-wrapped-container",
        r#"
import java.util.List;
import java.util.Optional;

class Orders {
  Optional<List<String>> find() { // want "an empty collection already expresses absence"
    return Optional.empty();
  }

  Optional<String> one() {
    return Optional.empty();
  }
}
"#,
    );
}

#[test]
fn approximate_math_constant() {
    example(
        "approximate-math-constant",
        r#"
class Circle {
  double area(double r) {
    double a = 3.14159 * r * r; // want "approximates `Math.PI`"
    double e = 2.718; // want "approximates `Math.E`"
    double b = 3.15;
    return a + e + b;
  }
}
"#,
    );
}

#[test]
fn redundant_throws() {
    example(
        "overlapping-throws",
        r#"
import java.io.FileNotFoundException;
import java.io.IOException;

class Files2 {
  void open() throws IOException, FileNotFoundException {} // want "`FileNotFoundException` is already covered"

  void read() throws Exception, IOException {} // want "`IOException` is already covered"

  void write() throws IOException, InterruptedException {}
}
"#,
    );
}
