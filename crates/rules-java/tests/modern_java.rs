//! The rules on newer language features and APIs: patterns, records, sealed types, `switch`,
//! text blocks, scoped values, virtual threads and the console.

mod common;
mod fixes;

use common::{example, rule};
use tx0_diagnostics::Applicability::{Safe, Unsafe};
use tx0_java_rules::pack_with;
use tx0_rule::testing::{check_example, run};

/// Checks a rule on an example with text blocks, which cannot carry `// want` comments on
/// their first line: the findings must start on the given lines, counted from 1.
fn text_block_example(name: &str, text: &str, lines: &[usize]) {
    let tree = tx0_java::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "the example is not valid Java: {:?}", tree.errors());
    let report = run(&pack_with(Vec::new()), rule(name).as_ref(), text);
    let found: Vec<usize> =
        report.findings.iter().map(|f| text[..f.span.start as usize].matches('\n').count() + 1).collect();
    assert_eq!(found, lines, "{name}: {:?}", report.findings);
}

#[test]
fn instanceof_then_cast() {
    example(
        "instanceof-then-cast",
        r#"
class Shapes {
  double area(Object shape, Object other) {
    if (shape instanceof Circle) {
      Circle c = (Circle) shape; // want "repeats an `instanceof` test"
      return c.r;
    }
    if (other instanceof Circle && ((Circle) other).r > 0) { // want "repeats an `instanceof` test"
      return 1;
    }
    if (shape instanceof Circle c) {
      return c.r;
    }
    Circle d = (Circle) other;
    return d.r;
  }
}
class Circle {
  double r;
}
"#,
    );
}

#[test]
fn single_line_text_block() {
    text_block_example(
        "single-line-text-block",
        "class Blocks {\n  String a = \"\"\"\n      hello\n      \"\"\";\n  String b = \"\"\"\n      hello\n      world\n      \"\"\";\n}\n",
        &[2],
    );
}

#[test]
fn needless_text_block_escape() {
    text_block_example(
        "needless-text-block-escape",
        "class Blocks {\n  String a = \"\"\"\n      say \\\"hi\\\"\n      \"\"\";\n  String b = \"\"\"\n      one\\ntwo\n      \"\"\";\n  String c = \"\"\"\n      three \\\"\"\" quotes\n      \"\"\";\n}\n",
        &[2, 5],
    );
}

#[test]
fn mixed_text_block_indent() {
    text_block_example(
        "mixed-text-block-indent",
        "class Blocks {\n  String a = \"\"\"\n\t\tone\n        two\n        \"\"\";\n  String b = \"\"\"\n        one\n        two\n        \"\"\";\n}\n",
        &[2],
    );
}

#[test]
fn text_block_in_expression() {
    text_block_example(
        "multiline-literal-in-operand",
        "class Blocks {\n  String a = \"x\" + \"\"\"\n      y\n      z\n      \"\"\";\n  String b = \"\"\"\n      y\n      z\n      \"\"\";\n}\n",
        &[2],
    );
}

#[test]
fn concatenated_lines() {
    example(
        "concatenated-lines",
        r#"
class Queries {
  String a = "select *\n" + "from t\n" + "where x = 1"; // want "one text block"
  String b = "select *" + " from t";
  String c = "a\n" + "b\n" + c();
  String c() { return ""; }
}
"#,
    );
}

#[test]
fn collect_to_list() {
    let text = r#"
import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.Stream;

class Lists {
  List<String> run(Stream<String> items) {
    List<String> a = items.collect(Collectors.toList()); // want "without a collector"
    return items.collect(Collectors.toSet()).stream().toList();
  }
}
"#;
    example("collectors-to-list-call", text);
    let (out, applicabilities) = fixes::fixed_on("collectors-to-list-call", "17", text);
    assert!(out.contains("List<String> a = items.toList();"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe]);
    // Without a known version, the finding stays without a fix; before Java 16 there is none.
    assert!(on("collectors-to-list-call", None, text).iter().all(|f| f.fix.is_none()));
    assert_eq!(on("collectors-to-list-call", None, text).len(), 1);
    assert!(on("collectors-to-list-call", Some("8"), text).is_empty());
}

/// The findings of the rule `name` on `text`, for a build file that compiles for `release`.
fn on(name: &str, release: Option<&str>, text: &str) -> Vec<tx0_diagnostics::Finding> {
    let rule = common::rule(name);
    let setup =
        tx0_rule::testing::Setup { path: "A.java", project: release, ..tx0_rule::testing::Setup::default() };
    tx0_rule::testing::run_as(&tx0_java_rules::pack_with(Vec::new()), rule.as_ref(), text, &setup).findings
}

#[test]
fn data_class_as_record() {
    example(
        "data-class-as-record",
        r#"
final class Point { // want "only carries data"
  private final int x;
  private final int y;
  Point(int x, int y) {
    this.x = x;
    this.y = y;
  }
  int x() {
    return x;
  }
  public String toString() {
    return x + "," + y;
  }
}
final class Counter {
  private int count;
  Counter(int count) {
    this.count = count;
  }
  void add() {
    count++;
  }
}
"#,
    );
}

#[test]
fn stacked_case_labels() {
    example(
        "stacked-case-labels",
        r#"
class Labels {
  int run(int a) {
    switch (a) {
      case 1: // want "falls through to the next one"
      case 2:
        return 1;
      case 3:
        return 3;
      case 4:
      default:
        return 0;
    }
  }
}
"#,
    );
}

#[test]
fn inferable_local_type() {
    let text = r#"
import java.util.ArrayList;
import java.util.List;

class Locals {
  void run() {
    StringBuilder text = new StringBuilder(); // want "`var` would infer it"
    List<String> items = new ArrayList<>();
    ArrayList<String> copy = new ArrayList<>();
    Runnable task = new Runnable() {
      public void run() {}
    };
  }
}
"#;
    example("inferable-local-type", text);
    let (out, applicabilities) = fixes::fixed_on("inferable-local-type", "11", text);
    assert!(out.contains("var text = new StringBuilder();"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe]);
    assert!(on("inferable-local-type", None, text).iter().all(|f| f.fix.is_none()));
    assert!(on("inferable-local-type", Some("8"), text).is_empty());
}

#[test]
fn arrow_case_block() {
    let text = r#"
class Arrows {
  int run(int a) {
    int b = switch (a) {
      case 1 -> {
        yield 10; // want "only yields a value"
      }
      case 2 -> 20;
      default -> {
        int c = a * 2;
        yield c;
      }
    };
    switch (a) {
      case 1 -> {
        b++;
        break; // want "does nothing"
      }
      default -> b--;
    }
    return b;
  }
}
"#;
    example("arrow-case-block", text);
}

#[test]
fn redundant_record_member() {
    example(
        "redundant-record-member",
        r#"
record Point(int x, int y) {
  Point(int x, int y) { // want "already provides"
    this.x = x;
    this.y = y;
  }
  public int x() { // want "already provides"
    return x;
  }
  public int y() {
    return Math.abs(y);
  }
}
record Range(int low, int high) {
  Range { // want "already provides"
  }
}
record Checked(int low) {
  Checked {
    if (low < 0) {
      throw new IllegalArgumentException();
    }
  }
}
"#,
    );
}

#[test]
fn record_serial_version() {
    example(
        "record-serial-version",
        r#"
import java.io.Serializable;

record Point(int x) implements Serializable {
  private static final long serialVersionUID = 0L; // want "without declaring it"
}
record Other(int x) implements Serializable {
  private static final long serialVersionUID = 42L;
}
"#,
    );
}

#[test]
fn ignored_record_serialization_member() {
    example(
        "record-serialization-hook-unused",
        r#"
import java.io.ObjectOutputStream;
import java.io.ObjectStreamField;
import java.io.Serializable;

record Point(int x) implements Serializable {
  private static final ObjectStreamField[] serialPersistentFields = {}; // want "ignores this member"
  private void writeObject(ObjectOutputStream out) { // want "ignores this member"
  }
  private Object writeReplace() {
    return this;
  }
}
"#,
    );
}

#[test]
fn accessor_before_assignment() {
    example(
        "accessor-before-assignment",
        r#"
record Range(int low, int high) {
  Range {
    if (low() > high) { // want "before its field is assigned"
      throw new IllegalArgumentException();
    }
  }
}
record Span(int from, int to) {
  Span(int from, int to) {
    int width = to() - from; // want "before its field is assigned"
    this.from = from;
    this.to = to;
    int again = from();
  }
}
"#,
    );
}

#[test]
fn record_field_reflection() {
    example(
        "record-field-reflection",
        r#"
import java.lang.reflect.Field;

record Point(int x) {}

class Hack {
  void run() throws Exception {
    Field f = Point.class.getDeclaredField("x");
    f.setAccessible(true); // want "cannot be changed through reflection"
    Point.class.getDeclaredField("x").setAccessible(true); // want "cannot be changed"
    Field g = Hack.class.getDeclaredField("y");
    g.setAccessible(true);
  }
  int y;
}
"#,
    );
}

#[test]
fn switch_as_expression() {
    example(
        "value-switch-statement",
        r#"
class Switches {
  String name(int a) {
    String b;
    switch (a) { // want "as a switch expression would"
      case 1:
        b = "one";
        break;
      case 2:
        b = "two";
        break;
      default:
        b = "many";
        break;
    }
    switch (a) { // want "as a switch expression would"
      case 1:
        return "one";
      case 2:
        return "two";
      default:
        return b;
    }
  }
  void other(int a) {
    switch (a) {
      case 1:
        run();
        break;
      default:
        break;
    }
  }
  void run() {}
}
"#,
    );
}

#[test]
fn if_chain_as_switch() {
    example(
        "if-chain-as-switch",
        r#"
class Chains {
  int run(int kind, String name) {
    if (kind == 1) { // want "as a switch would"
      return 10;
    } else if (kind == 2) {
      return 20;
    } else if (kind == MAX) {
      return 30;
    }
    if ("a".equals(name)) { // want "as a switch would"
      return 1;
    } else if (name.equals("b")) {
      return 2;
    } else if ("c".equals(name)) {
      return 3;
    }
    if (kind == 1) {
      return 1;
    } else if (name == null) {
      return 2;
    } else if (kind == 3) {
      return 3;
    }
    return 0;
  }
  static final int MAX = 9;
}
"#,
    );
}

#[test]
fn lone_if_in_pattern_case() {
    example(
        "pattern-case-wrapping-if",
        r#"
class Guards {
  void run(Object o) {
    switch (o) {
      case String s -> {
        if (s.isEmpty()) { // want "`when` guard"
          stop();
        }
      }
      case Integer i when i > 0 -> stop();
      default -> {
        if (o == null) {
          stop();
        }
      }
    }
  }
  void stop() {}
}
"#,
    );
}

#[test]
fn record_pattern_candidate() {
    example(
        "record-pattern-candidate",
        r#"
record Point(int x, int y) {}

class Patterns {
  int run(Object o) {
    if (o instanceof Point p) { // want "only taken apart"
      return p.x() + p.y();
    }
    if (o instanceof Point q) {
      return q.hashCode();
    }
    if (o instanceof String s) {
      return s.length();
    }
    return 0;
  }
}
"#,
    );
}

#[test]
fn unused_pattern_component() {
    example(
        "unused-pattern-component",
        r#"
record Point(int x, int y) {}

class Patterns {
  int run(Object o) {
    if (o instanceof Point(int x, int y)) { // want "never used"
      return x;
    }
    if (o instanceof Point(int x, int _)) {
      return x;
    }
    return 0;
  }
}
"#,
    );
}

#[test]
fn typed_unnamed_variable() {
    example(
        "typed-unnamed-variable",
        r#"
import java.util.List;

class Unnamed {
  int count(List<String> items) {
    int total = 0;
    for (String _ : items) { // want "`var` would do"
      total++;
    }
    for (var _ : items) {
      total++;
    }
    return total;
  }
}
"#,
    );
}

/// Only for a build known to compile for Java 22, where `_` exists: in most projects the
/// version was older or set where the rule does not look (52 judged findings, 7 real).
#[test]
fn unused_catch_parameter() {
    let text = r#"
class Catches {
  int parse(String text) {
    try {
      return Integer.parseInt(text);
    } catch (NumberFormatException e) { // want "never used"
      return 0;
    }
  }
  int other(String text) {
    try {
      return Integer.parseInt(text);
    } catch (NumberFormatException e) {
      throw new IllegalStateException(e);
    }
  }
}
"#;
    let rule = common::rule("ignored-caught-exception");
    let pack = tx0_java_rules::pack_with(Vec::new());
    tx0_rule::testing::check_example_in(&pack, rule.as_ref(), text, Some("22"));
    let plain = text.replace(" // want \"never used\"", "");
    for release in [None, Some("21"), Some("8")] {
        tx0_rule::testing::check_example_in(&pack, rule.as_ref(), &plain, release);
    }
}

#[test]
fn markdown_doc_with_html() {
    let pack = pack_with(Vec::new());
    check_example(
        &pack,
        rule("markdown-doc-with-html").as_ref(),
        r#"
class Docs {
  /// Returns the size. // want "HTML or Javadoc"
  /// <p>Never negative. // want "HTML or Javadoc"
  int size() {
    return 0;
  }
  /// Returns `count`, never negative.
  int count() {
    return 0;
  }
}
"#
        .replace("size. // want \"HTML or Javadoc\"", "size.")
        .as_str(),
    );
}

#[test]
fn explicit_default_gatherer_part() {
    example(
        "explicit-default-gatherer-part",
        r#"
import java.util.stream.Gatherer;

class Gatherers {
  Object run() {
    Object a = Gatherer.ofSequential(() -> 0, (s, e, d) -> true, Gatherer.defaultFinisher()); // want "shorter factory"
    Object b = Gatherer.ofSequential((s, e, d) -> true);
    return a;
  }
}
"#,
    );
}

#[test]
fn method_body_builder() {
    example(
        "method-body-builder",
        r#"
class Classes {
  void run(Object builder, Object code) {
    builder.withMethod("run", null, 1, m -> m.withCode(code)); // want "withMethodBody"
    builder.withMethod("run", null, 1, m -> m.withFlags(1));
  }
}
"#,
    );
}

#[test]
fn unstored_scoped_value() {
    example(
        "unstored-scoped-value",
        r#"
class Scopes {
  static final ScopedValue<String> USER = ScopedValue.newInstance();
  ScopedValue<String> other = ScopedValue.newInstance(); // want "not kept in a static final field"
  void run() {
    ScopedValue<String> local = ScopedValue.newInstance(); // want "not kept"
  }
}
"#,
    );
}

#[test]
fn discarded_scoped_binding() {
    example(
        "discarded-scoped-binding",
        r#"
class Scopes {
  static final ScopedValue<String> USER = ScopedValue.newInstance();
  static final ScopedValue<String> ROLE = ScopedValue.newInstance();
  void run(Runnable task) {
    ScopedValue.where(USER, "a"); // want "binding is dropped"
    ScopedValue.where(USER, "a").where(ROLE, "b"); // want "binding is dropped"
    ScopedValue.where(USER, "a").run(task);
  }
}
"#,
    );
}

#[test]
fn virtual_thread_setting() {
    example(
        "virtual-thread-daemon-change",
        r#"
class Threads {
  void run(Runnable task) {
    Thread t = Thread.ofVirtual().unstarted(task);
    t.setDaemon(false); // want "ignore or reject"
    Thread.startVirtualThread(task).setPriority(1); // want "ignore or reject"
    Thread p = Thread.ofPlatform().unstarted(task);
    p.setDaemon(true);
  }
}
"#,
    );
}

#[test]
fn synchronized_in_virtual_thread() {
    example(
        "synchronized-in-virtual-thread",
        r#"
import java.util.concurrent.Executors;

class Pinned {
  final Object lock = new Object();
  void run() {
    Thread.startVirtualThread(() -> {
      synchronized (lock) { // want "pins the virtual thread"
        work();
      }
    });
    var pool = Executors.newVirtualThreadPerTaskExecutor();
    pool.submit(() -> {
      synchronized (lock) { // want "pins the virtual thread"
        work();
      }
    });
    new Thread(() -> {
      synchronized (lock) {
        work();
      }
    }).start();
  }
  void work() {}
}
"#,
    );
}

#[test]
fn several_main_methods() {
    example(
        "several-main-methods",
        r#"
class App {
  public static void main(String[] args) {}
  void main() {} // want "already declares"
}
"#,
    );
}

#[test]
fn console_reader_boilerplate() {
    example(
        "console-reader-boilerplate",
        r#"
import java.io.BufferedReader;
import java.io.InputStreamReader;

class Console {
  void run(java.io.InputStream in) {
    BufferedReader a = new BufferedReader(new InputStreamReader(System.in)); // want "IO.readln"
    BufferedReader b = new BufferedReader(new InputStreamReader(in));
  }
}
"#,
    );
}

#[test]
fn prompt_then_readln() {
    example(
        "prompt-then-readln",
        r#"
class Prompt {
  void run() {
    IO.print("Name: "); // want "can print this prompt"
    String name = IO.readln();
    IO.println(name);
    IO.println("done");
  }
}
"#,
    );
}

#[test]
fn logic_before_super_call() {
    example(
        "logic-before-super-call",
        r#"
class Base {
  Base(int a) {}
}
class Child extends Base {
  Child(int a, int b) {
    int c = a + b;
    int d = c * 2;
    int e = d - 1;
    int f = e / 2;
    super(f); // want "more than 3 statements"
  }
  Child(int a) {
    int c = Math.abs(a);
    super(c);
  }
}
"#,
    );
}

#[test]
fn manual_clamp() {
    example(
        "manual-clamp",
        r#"
class Clamp {
  int run(int v, int low, int high) {
    int a = Math.max(low, Math.min(v, high)); // want "Math.clamp"
    int b = Math.min(high, Math.max(low, v)); // want "Math.clamp"
    int c = Math.max(low, v);
    return a + b + c;
  }
}
"#,
    );
}

#[test]
fn reversed_copy() {
    example(
        "reversed-copy",
        r#"
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

class Reverse {
  void run(List<String> items) {
    List<String> copy = new ArrayList<>(items);
    Collections.reverse(copy); // want "`reversed()` gives a view"
    List<String> other = new ArrayList<>(items);
    other.add("x");
    Collections.reverse(other);
  }
}
"#,
    );
}

#[test]
fn reverse_index_loop() {
    example(
        "reverse-index-loop",
        r#"
import java.util.List;

class Backwards {
  void run(List<String> items) {
    for (int i = items.size() - 1; i >= 0; i--) { // want "`reversed()` would do it"
      use(items.get(i));
    }
    for (int i = items.size() - 1; i >= 0; i--) {
      use(i + items.get(i));
    }
  }
  void use(String s) {}
}
"#,
    );
}

#[test]
fn unordered_sorted_collection() {
    example(
        "unordered-sorted-collection",
        r#"
import java.util.Set;
import java.util.TreeSet;
import java.util.TreeMap;

class Item {
  int id;
}
class Ranked implements Comparable<Ranked> {
  public int compareTo(Ranked o) { return 0; }
}
class Sorted {
  Set<Item> a = new TreeSet<>(); // want "not Comparable"
  TreeMap<Item, String> b = new TreeMap<Item, String>(); // want "not Comparable"
  Set<Ranked> c = new TreeSet<>();
  Set<Item> d = new TreeSet<>((x, y) -> x.id - y.id);
  Set<String> e = new TreeSet<>();
}
"#,
    );
}

#[test]
fn thread_local_subclass() {
    example(
        "thread-local-subclass",
        r#"
class Locals {
  ThreadLocal<StringBuilder> a = new ThreadLocal<StringBuilder>() { // want "withInitial"
    protected StringBuilder initialValue() {
      return new StringBuilder();
    }
  };
  ThreadLocal<StringBuilder> b = ThreadLocal.withInitial(StringBuilder::new);
}
"#,
    );
}

#[test]
fn anonymous_functional_class() {
    example(
        "anonymous-functional-class",
        r#"
import java.util.Comparator;

class Anonymous {
  Runnable a = new Runnable() { // want "which a lambda would do"
    public void run() {
      System.out.println("run");
    }
  };
  Comparator<String> b = new Comparator<String>() { // want "which a lambda would do"
    public int compare(String x, String y) {
      return x.length() - y.length();
    }
  };
  Runnable c = new Runnable() {
    public void run() {
      System.out.println(this);
    }
  };
  Runnable d = new Runnable() {
    int count;
    public void run() {
      count++;
    }
  };
}
"#,
    );
}

#[test]
fn lambda_as_method_ref() {
    example(
        "lambda-as-method-ref",
        r#"
import java.util.function.Function;
import java.util.function.Supplier;

class Refs {
  void run(Refs other) {
    Function<String, String> a = s -> s.trim(); // want "method reference"
    Function<String, Integer> b = s -> parse(s); // want "method reference"
    Function<String, StringBuilder> c = s -> new StringBuilder(s); // want "method reference"
    Function<String, Integer> d = s -> other.parse(s); // want "method reference"
    Function<String, Integer> e = s -> parse(s.trim());
    Function<String, Integer> f = s -> make().parse(s);
    Supplier<String> g = () -> "x";
  }
  Integer parse(String s) { return 0; }
  Refs make() { return this; }
}
"#,
    );
}

#[test]
fn fixes_of_modern_rules() {
    let text = r"
class Arrows {
  int run(int a) {
    return switch (a) {
      case 1 -> {
        yield 10;
      }
      default -> 0;
    };
  }
}
";
    let (out, applicabilities) = fixes::fixed("arrow-case-block", text);
    assert!(out.contains("case 1 -> 10;"), "{out}");
    assert_eq!(applicabilities, vec![Safe]);
}
