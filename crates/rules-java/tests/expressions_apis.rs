//! The rules on expressions and library calls written the long or risky way: casts,
//! increments, formats, streams and collections.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability::{Safe, Unsafe};

#[test]
fn increment_in_expression() {
    example(
        "increment-in-expression",
        r#"
class Counters {
  int run(int[] items, int i) {
    items[i++] = 1; // want "part of a larger expression"
    int b = --i * 2; // want "part of a larger expression"
    i++;
    for (int j = 0; j < 3; j++) {
      i--;
    }
    Runnable r = () -> count++;
    return i;
  }
  int count;
}
"#,
    );
}

#[test]
fn continue_statement() {
    example(
        "continue-statement",
        r#"
class Loops {
  void run(int[] items) {
    for (int item : items) {
      if (item < 0) {
        continue; // want "skips the rest"
      }
      use(item);
    }
  }
  void use(int item) {}
}
"#,
    );
}

#[test]
fn conditional_operator() {
    example(
        "conditional-operator",
        r#"
class Choice {
  int run(boolean a) {
    return a ? 1 : 2; // want "chosen with"
  }
}
"#,
    );
}

#[test]
fn redundant_cast() {
    let text = r#"
class Casts {
  long run(int a, String s, Object o, double d) {
    int b = (int) a; // want "already has the type"
    String t = (String) s; // want "already has the type"
    String u = (String) o;
    long c = (long) a;
    int e = (int) d;
    return b + c + e;
  }
}
"#;
    example("cast-to-own-type", text);
    let (out, applicabilities) = fixes::fixed("cast-to-own-type", text);
    assert!(out.contains("int b = a;") && out.contains("String t = s;"), "{out}");
    assert_eq!(applicabilities, vec![Safe, Safe]);
}

#[test]
fn random_double_to_int() {
    example(
        "random-double-to-int",
        r#"
import java.util.Random;

class Dice {
  int run(Random random, int n) {
    int a = (int) (Math.random() * n); // want "`nextInt` picks evenly"
    int b = (int) (random.nextDouble() * 6); // want "`nextInt` picks evenly"
    int c = random.nextInt(n);
    int d = (int) (n * 0.5);
    return a + b + c + d;
  }
}
"#,
    );
}

#[test]
fn for_each_add() {
    example(
        "for-each-add",
        r#"
import java.util.ArrayList;
import java.util.List;

class Streams {
  void run(List<String> items) {
    List<String> out = new ArrayList<>();
    items.stream().filter(s -> !s.isEmpty()).forEach(out::add); // want "fills a collection from outside"
    items.forEach(out::add);
    items.stream().forEach(System.out::println);
  }
}
"#,
    );
}

#[test]
fn result_set_is_last() {
    example(
        "result-set-lookahead",
        r#"
import java.sql.ResultSet;

class Rows {
  void run(ResultSet rows, Cursor cursor) throws Exception {
    while (rows.next()) {
      if (rows.isLast()) { // want "read ahead"
        break;
      }
    }
    cursor.isLast();
  }
  interface Cursor {
    boolean isLast();
  }
}
"#,
    );
}

#[test]
fn linear_collection_access() {
    example(
        "linear-collection-access",
        r#"
import java.util.LinkedList;
import java.util.List;
import java.util.concurrent.ConcurrentLinkedQueue;

class Linear {
  void run(LinkedList<String> linked, List<String> list, ConcurrentLinkedQueue<String> queue) {
    for (int i = 0; i < 10; i++) {
      linked.get(i); // want "walks it from the start"
      list.get(i);
    }
    linked.get(0);
    int n = queue.size(); // want "counted element by element"
  }
}
"#,
    );
}

#[test]
fn literal_in_assertion() {
    example(
        "literal-in-assertion",
        r#"
class Checks {
  void run(boolean done, Object value) {
    assertEquals(true, done); // want "compares with `true`"
    assertEquals(null, value); // want "compares with `null`"
    assertEquals(3, value);
  }
  void assertEquals(Object a, Object b) {}
}
"#,
    );
}

#[test]
fn commons_date_truncate() {
    example(
        "commons-date-truncate",
        r#"
import java.util.Calendar;
import java.util.Date;
import org.apache.commons.lang3.time.DateUtils;

class Days {
  Date run(Date date) {
    return DateUtils.truncate(date, Calendar.DATE); // want "truncatedTo"
  }
}
"#,
    );
}

#[test]
fn format_newline_escape() {
    example(
        "format-newline-escape",
        r#"
class Output {
  void run(int count) {
    System.out.printf("count %d\n", count); // want "`%n`"
    String a = String.format("count %d\n", count); // want "`%n`"
    String b = String.format("count %d%n", count);
    String c = "line\n" + count;
  }
}
"#,
    );
}

#[test]
fn stream_of_primitive_array() {
    example(
        "primitive-array-stream-of",
        r#"
import java.util.stream.Stream;

class Arrays2 {
  void run(int[] numbers, String[] names) {
    long a = Stream.of(numbers).count(); // want "one element"
    long b = Stream.of(names).count();
  }
}
"#,
    );
}

#[test]
fn file_existence_check() {
    example(
        "file-existence-check",
        r#"
import java.nio.file.Files;
import java.nio.file.Path;

class Paths2 {
  boolean run(Path path) {
    return Files.exists(path); // want "out of date"
  }
}
"#,
    );
}

#[test]
fn stream_peek() {
    example(
        "peek-in-pipeline",
        r#"
import java.util.List;

class Peek {
  long run(List<String> items) {
    return items.stream().peek(System.out::println).count(); // want "runs only for the elements"
  }
}
"#,
    );
}

#[test]
fn assert_on_parameter() {
    example(
        "assert-on-parameter",
        r#"
class Asserts {
  public void run(String name) {
    assert name != null; // want "only with assertions enabled"
    int local = 3;
    assert local > 0;
  }
  void inner(String name) {
    assert name != null;
  }
}
"#,
    );
}

#[test]
fn hex_byte_without_padding() {
    example(
        "hex-byte-without-padding",
        r#"
class Hex {
  String run(byte[] digest) {
    StringBuilder out = new StringBuilder();
    for (byte b : digest) {
      out.append(Integer.toHexString(b & 0xff)); // want "lose their leading zero"
    }
    for (byte b : digest) {
      String h = Integer.toHexString(b & 0xff);
      if (h.length() == 1) {
        out.append('0');
      }
      out.append(h);
    }
    return out.toString();
  }
}
"#,
    );
}

#[test]
fn capacity_from_key() {
    example(
        "capacity-from-key",
        r#"
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

class Groups {
  Map<Integer, List<String>> byId = new HashMap<>();
  Map<String, List<String>> byName = new HashMap<>();
  void run(int id, String name) {
    byId.computeIfAbsent(id, ArrayList::new).add(name); // want "becomes the capacity"
    byName.computeIfAbsent(name, k -> new ArrayList<>()).add(name);
    byId.computeIfAbsent(id, k -> new ArrayList<>()).add(name);
  }
}
"#,
    );
}

#[test]
fn format_without_arguments() {
    let text = r#"
class Formats {
  String run(int x) {
    String a = String.format("done"); // want "nothing to fill in"
    String b = String.format("%s", x); // want "`String.valueOf`"
    String c = String.format("100%%");
    return a + b + c;
  }
}
"#;
    example("format-without-arguments", text);
}

#[test]
fn format_passed_to_formatter() {
    example(
        "format-passed-to-formatter",
        r#"
class Logging {
  Logger log;
  void run(int x) {
    log.info(String.format("value %d", x)); // want "formats its arguments itself"
    System.out.printf(String.format("value %d", x)); // want "formats its arguments itself"
    System.out.println(String.format("value %d", x));
  }
  interface Logger {
    void info(String message);
  }
}
"#,
    );
}

#[test]
fn collections_sort() {
    let text = r#"
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

class Sorts {
  void run(List<String> items, Comparator<String> order) {
    Collections.sort(items); // want "sorts the list directly"
    Collections.sort(items, order); // want "sorts the list directly"
  }
}
"#;
    example("static-list-sort", text);
    let (out, applicabilities) = fixes::fixed("static-list-sort", text);
    assert!(out.contains("items.sort(null);") && out.contains("items.sort(order);"), "{out}");
    assert_eq!(applicabilities, vec![Safe, Safe]);
}

#[test]
fn needless_qualified_this() {
    let text = r#"
class Outer {
  int size;
  int run() {
    return Outer.this.size; // want "already refers to this class"
  }
  class Inner {
    int get() {
      return Outer.this.size;
    }
  }
}
"#;
    example("needless-qualified-this", text);
    let (out, _) = fixes::fixed("needless-qualified-this", text);
    assert!(out.contains("return this.size;"), "{out}");
}

#[test]
fn mixed_operator_precedence() {
    example(
        "mixed-operator-precedence",
        r#"
class Precedence {
  boolean run(boolean a, boolean b, boolean c, int x, int n, int mask) {
    boolean p = a || b && c; // want "`&&` inside `||`"
    int q = x << n + 1; // want "`+` inside `<<`"
    boolean r = (mask & 4) == 0;
    boolean s = a || (b && c);
    return p && r && s && q > 0;
  }
}
"#,
    );
}

#[test]
fn varargs_method() {
    example(
        "variable-arity-parameter",
        r#"
class Varargs {
  void log(String format, Object... args) { // want "variable number of arguments"
  }
  public static void main(String... args) {}
  void plain(Object[] args) {}
}
"#,
    );
}

#[test]
fn hardcoded_path() {
    example(
        "hardcoded-path",
        r#"
class Paths3 {
  String a = "/home/build/data"; // want "only exists on some machines"
  String b = "C:\\data\\input"; // want "only exists on some machines"
  String c = "file:/tmp/x"; // want "only exists on some machines"
  String d = "/api/users";
  String e = "relative/path";
}
"#,
    );
}

#[test]
fn literal_last_in_equals() {
    let text = r#"
class Equals {
  boolean run(String name) {
    boolean a = name.equals("admin"); // want "safe against null"
    boolean b = "admin".equals(name);
    return a || b;
  }
}
"#;
    example("literal-last-in-equals", text);
    let (out, applicabilities) = fixes::fixed("literal-last-in-equals", text);
    assert!(out.contains("boolean a = \"admin\".equals(name);"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe]);
}

#[test]
fn value_of_in_concatenation() {
    let text = r#"
class Values {
  String run(int id, StringBuilder out, char[] chars) {
    String a = "id: " + String.valueOf(id); // want "converted to a string here anyway"
    out.append(String.valueOf(id)); // want "converted to a string here anyway"
    String b = "chars: " + String.valueOf(chars);
    String c = String.valueOf(id);
    return a + b + c;
  }
}
"#;
    example("value-of-in-concatenation", text);
    let (out, _) = fixes::fixed("value-of-in-concatenation", text);
    assert!(out.contains("\"id: \" + id;") && out.contains("out.append(id);"), "{out}");
}

#[test]
fn several_checked_exceptions() {
    example(
        "wide-checked-throws",
        r#"
import java.io.IOException;
import java.sql.SQLException;

class Throws {
  public void run() throws IOException, SQLException { // want "several checked exceptions"
  }
  public void other() throws IOException, IllegalStateException {
  }
}
"#,
    );
}

#[test]
fn instance_constant_field() {
    let text = r#"
class Limits {
  private final int limit = 10; // want "its own copy of this constant"
  private static final int MAX = 20;
  private final int[] sizes = {1};
  private final Object lock = new Object();
}
"#;
    example("instance-constant-field", text);
    let (out, applicabilities) = fixes::fixed("instance-constant-field", text);
    assert!(out.contains("private static final int limit = 10;"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe]);
}
