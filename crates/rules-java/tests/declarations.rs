//! The rules on declarations, members and contracts: fields, constructors, parameters,
//! enums, exceptions and charsets.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability::{Safe, Unsafe};

#[test]
fn label_in_switch() {
    example(
        "label-in-switch",
        r#"
class Labels {
  int run(int a) {
    int b = 0;
    switch (a) {
      case 1:
        b = 1;
      defualt: // want "is a label here"
        b = 2;
    }
    return b;
  }
}
"#,
    );
}

#[test]
fn fields_without_constructor() {
    example(
        "fields-without-constructor",
        r#"
class Holder { // want "no constructor"
  private String name;
  String name() { return name; }
}
class Built {
  private String name;
  Built(String name) { this.name = name; }
}
class Initialized {
  private String name = "";
}
"#,
    );
}

#[test]
fn logger_declaration() {
    example(
        "logger-declaration",
        r#"
class Service {
  private static final Logger LOG = null;
  Logger other = null; // want "not private static final"
  interface Logger {}
}
"#,
    );
}

#[test]
fn locale_free_case_change() {
    example(
        "locale-free-case-change",
        r#"
import java.util.Locale;

class Case {
  String run(String s, char c) {
    String a = s.toLowerCase(); // want "default locale"
    String b = s.toUpperCase(Locale.ROOT);
    char d = Character.toUpperCase(c);
    return a + b + d;
  }
}
"#,
    );
}

#[test]
fn boolean_selector_parameter() {
    example(
        "boolean-selector-parameter",
        r#"
class Render {
  public void render(boolean compact) { // want "only chooses between two bodies"
    if (compact) {
      small();
    } else {
      large();
    }
  }
  public void other(boolean compact) {
    small();
    if (compact) {
      large();
    }
  }
  void small() {}
  void large() {}
}
"#,
    );
}

#[test]
fn utility_class_instance() {
    example(
        "utility-class-instance",
        r#"
class Util {
  static int twice(int x) { return x * 2; }
}
class Thing {
  int value;
}
class Use {
  Object a = new Util(); // want "only static members"
  Object b = new Thing();
}
"#,
    );
}

#[test]
fn main_throws() {
    example(
        "main-throws",
        r#"
class App {
  public static void main(String[] args) throws Exception { // want "raw stack trace"
  }
}
"#,
    );
}

#[test]
fn protected_in_final_class() {
    let text = r#"
final class Box {
  protected int size; // want "no subclass"
  protected void grow() { // want "no subclass"
  }
  @Override
  protected Object clone() {
    return this;
  }
}
"#;
    example("protected-in-final-class", text);
    let (out, applicabilities) = fixes::fixed("protected-in-final-class", text);
    assert!(out.contains("  int size;") && out.contains("  void grow()"), "{out}");
    assert_eq!(applicabilities, vec![Safe, Safe]);
}

#[test]
fn float_math_into_double() {
    example(
        "float-math-into-double",
        r#"
class Area {
  double run(float w, float h, double d) {
    double a = w * h; // want "float precision"
    double b = d * h;
    float c = w * h;
    return w + h; // want "float precision"
  }
}
"#,
    );
}

#[test]
fn predictable_string_operation() {
    example(
        "predictable-string-operation",
        r#"
class Strings {
  String run(String text, int i) {
    String a = text.substring(0); // want "known in advance"
    String b = text.replace("a", "a"); // want "known in advance"
    String c = text.substring(i, i); // want "known in advance"
    String d = text.substring(1);
    return a + b + c + d;
  }
}
"#,
    );
}

#[test]
fn static_access_via_instance() {
    let text = r#"
class Counter {
  static int total;
  int own;
  static Counter create() { return new Counter(); }
}
class Use {
  int run(Counter counter) {
    int a = counter.total; // want "belongs to `Counter`"
    Counter b = counter.create(); // want "belongs to `Counter`"
    return a + counter.own + Counter.total;
  }
}
"#;
    example("static-access-via-instance", text);
    let (out, _) = fixes::fixed("static-access-via-instance", text);
    assert!(out.contains("int a = Counter.total;") && out.contains("Counter b = Counter.create();"), "{out}");
}

#[test]
fn swapped_arguments() {
    example(
        "swapped-arguments",
        r#"
class Shapes {
  void resize(int width, int height) {}
  void run(int width, int height) {
    resize(height, width); // want "in another order"
    resize(width, height);
    resize(width, width);
  }
}
"#,
    );
}

#[test]
fn method_returns_constant() {
    example(
        "literal-only-body",
        r#"
class Config {
  int limit() { // want "only returns a constant"
    return 10;
  }
  int size(int x) {
    return 10;
  }
  Object none() {
    return null;
  }
}
"#,
    );
}

#[test]
fn array_for_varargs() {
    let text = r#"
import java.util.Arrays;
import java.util.List;

class Arrays3 {
  void run(int x) {
    List<String> a = Arrays.asList(new String[] {"a", "b"}); // want "spells out the variable arguments"
    String b = String.format("%s %s", new Object[] {x, x}); // want "spells out the variable arguments"
    List<int[]> c = Arrays.asList(new int[] {1, 2});
  }
}
"#;
    example("array-for-varargs", text);
    let (out, applicabilities) = fixes::fixed("array-for-varargs", text);
    assert!(out.contains("Arrays.asList(\"a\", \"b\")") && out.contains("\"%s %s\", x, x)"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe, Unsafe]);
}

#[test]
fn stream_chain_shortcut() {
    example(
        "stream-chain-shortcut",
        r#"
import java.util.List;

class Chains {
  boolean run(List<String> items) {
    boolean a = items.stream().filter(String::isEmpty).findFirst().isPresent(); // want "`anyMatch` answers"
    boolean b = items.stream().filter(String::isEmpty).count() > 0; // want "without counting"
    boolean c = !items.stream().anyMatch(String::isEmpty); // want "`noneMatch`"
    boolean d = items.stream().anyMatch(String::isEmpty);
    return a || b || c || d;
  }
}
"#,
    );
}

#[test]
fn file_delete_status() {
    example(
        "file-delete-status",
        r#"
import java.io.File;

class Cleanup {
  void run(File file, String path) {
    file.delete(); // want "say why deleting fails"
    new File(path).delete(); // want "say why deleting fails"
  }
}
"#,
    );
}

#[test]
fn redundant_collector() {
    example(
        "top-level-collector",
        r#"
import java.util.List;
import java.util.stream.Collectors;

class Collect {
  Object run(List<String> items) {
    long a = items.stream().collect(Collectors.counting()); // want "`counting` at the top level"
    Object b = items.stream().collect(Collectors.groupingBy(String::length, Collectors.counting()));
    return a + "" + b;
  }
}
"#,
    );
}

#[test]
fn enum_compared_with_equals() {
    let text = r#"
import java.util.concurrent.TimeUnit;

enum Color { RED, GREEN }

class Colors {
  boolean run(Color c, TimeUnit unit) {
    boolean a = c.equals(Color.RED); // want "compare with `==`"
    boolean b = unit.equals(TimeUnit.SECONDS); // want "compare with `==`"
    boolean d = c == Color.GREEN;
    return a || b || d;
  }
}
"#;
    example("enum-compared-with-equals", text);
    let (out, applicabilities) = fixes::fixed("enum-compared-with-equals", text);
    assert!(out.contains("boolean a = c == Color.RED;"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe, Unsafe]);
}

#[test]
fn substring_then_search() {
    example(
        "substring-then-search",
        r#"
class Search {
  int run(String text, int from) {
    int a = text.substring(from).indexOf('x'); // want "without copying"
    boolean b = text.substring(from).startsWith("ab"); // want "without copying"
    int c = text.indexOf('x', from);
    return a + c + (b ? 1 : 0);
  }
}
"#,
    );
}

#[test]
fn charset_by_name() {
    let text = r#"
import java.nio.charset.Charset;

class Charsets {
  void run(String text, byte[] data) throws Exception {
    Charset a = Charset.forName("UTF-8"); // want "`StandardCharsets.UTF_8`"
    byte[] b = text.getBytes("utf-8"); // want "`StandardCharsets.UTF_8`"
    String c = new String(data, "ISO-8859-1"); // want "`StandardCharsets.ISO_8859_1`"
    Charset d = Charset.forName("windows-1252");
  }
}
"#;
    example("charset-by-name", text);
}

#[test]
fn library_type_with_jdk_equivalent() {
    example(
        "library-type-with-jdk-equivalent",
        r#"
import com.google.common.base.Optional; // want "`java.util.Optional`"
import com.google.common.base.Preconditions;

class Library {
  Optional<String> name;
}
"#,
    );
}

#[test]
fn loop_variable_wider_than_elements() {
    example(
        "loop-variable-wider-than-elements",
        r#"
import java.util.List;

class Loops2 {
  void run(List<String> names, List<?> any) {
    for (Object name : names) { // want "more specific type"
      use(name);
    }
    for (String name : names) {
      use(name);
    }
    for (Object item : any) {
      use(item);
    }
  }
  void use(Object o) {}
}
"#,
    );
}

#[test]
fn serial_version_without_serializable() {
    example(
        "serial-version-without-serializable",
        r#"
class Plain {
  private static final long serialVersionUID = 1L; // want "not serializable"
}
class Saved implements java.io.Serializable {
  private static final long serialVersionUID = 1L;
}
"#,
    );
}

#[test]
fn final_type_bound() {
    example(
        "final-type-bound",
        r#"
import java.util.List;

final class Sealed {}

class Bounds<T extends String> { // want "final class"
  List<? extends Integer> a; // want "final class"
  List<? extends Sealed> b; // want "final class"
  List<? extends Number> c;
}
"#,
    );
}

#[test]
fn redundant_subclass_catch() {
    example(
        "subclass-handler-duplicates-parent",
        r#"
import java.io.FileNotFoundException;
import java.io.IOException;

class Handlers {
  void run() {
    try {
      read();
    } catch (FileNotFoundException e) { // want "does the same for this exception"
      log(e);
    } catch (IOException e) {
      log(e);
    }
    try {
      read();
    } catch (FileNotFoundException e) {
      log(null);
    } catch (IOException e) {
      log(e);
    }
  }
  void read() throws IOException {}
  void log(Exception e) {}
}
"#,
    );
}

#[test]
fn boxed_boolean_condition() {
    example(
        "boxed-boolean-condition",
        r#"
class Flags {
  Boolean enabled;
  void run(boolean plain) {
    if (enabled) { // want "throws when it is null"
      stop();
    }
    if (plain && !enabled) { // want "throws when it is null"
      stop();
    }
    if (plain) {
      stop();
    }
  }
  void stop() {}
}
"#,
    );
}

#[test]
fn null_varargs_argument() {
    example(
        "null-varargs-argument",
        r#"
import java.lang.reflect.Method;

class Reflect {
  void run(Method method, Object target) throws Exception {
    method.invoke(target, null); // want "whole array of arguments"
    Method m = Reflect.class.getMethod("run", null); // want "whole array of arguments"
    method.invoke(target);
    method.invoke(target, (Object) null);
  }
}
"#,
    );
}

#[test]
fn public_abstract_constructor() {
    let text = r#"
abstract class Shape {
  public Shape() { // want "only subclasses can call"
  }
}
class Square {
  public Square() {
  }
}
"#;
    example("public-abstract-constructor", text);
    let (out, applicabilities) = fixes::fixed("public-abstract-constructor", text);
    assert!(out.contains("protected Shape()"), "{out}");
    assert_eq!(applicabilities, vec![Safe]);
}

#[test]
fn hash_capacity_from_size() {
    example(
        "hash-capacity-from-size",
        r#"
import java.util.HashMap;
import java.util.List;
import java.util.Map;

class Maps {
  void run(List<String> items) {
    Map<String, Integer> a = new HashMap<>(items.size()); // want "resizes before it is reached"
    Map<String, Integer> b = new HashMap<>(16);
  }
}
"#,
    );
}
