//! The rules on class structure and declarations as a whole: documentation, nesting,
//! constructors, deprecation and naming.

mod common;

use common::{example, example_where_comments_matter, rule};
use tx0_java_rules::pack_with;
use tx0_rule::testing::check_example;

/// Checks a rule whose findings the variant that adds a class would change, as that class
/// has a field without modifiers named like it.
fn check_only(name: &str, text: &str) {
    check_example(&pack_with(Vec::new()), rule(name).as_ref(), text);
}

#[test]
fn undocumented_public_api() {
    example_where_comments_matter(
        "public-member-without-doc",
        r#"
/** Shapes. */
public class Shapes {
  public int count; // want "no documentation comment"
  /** The size. */
  public int size;
  public void draw() { // want "no documentation comment"
  }
  /// Clears the shapes.
  public void clear() {
  }
  @Override
  public String toString() {
    return "";
  }
  void hidden() {
  }
}
class Internal {
  public void open() {
  }
}
"#,
    );
}

#[test]
fn inner_class_could_be_static() {
    example(
        "inner-class-could-be-static",
        r#"
class Outer {
  int size;
  static int total;
  class Point { // want "never uses its enclosing instance"
    int x;
    int twice() {
      return x * 2 + total;
    }
  }
  class Reader {
    int read() {
      return size;
    }
  }
  class Caller {
    void run() {
      helper();
    }
  }
  void helper() {}
}
"#,
    );
}

#[test]
fn extensible_without_public_constructor() {
    example(
        "private-constructors-non-final",
        r#"
class Registry { // want "not final"
  private Registry() {}
}
final class Closed {
  private Closed() {}
}
class Base {
  private Base() {}
  static class Child extends Base {}
}
"#,
    );
}

#[test]
fn redundant_abstract_method() {
    example(
        "redundant-abstract-method",
        r#"
interface Shape {
  double area();
}
abstract class Base implements Shape {
  public abstract double area(); // want "repeats one of an implemented interface"
  abstract String name();
}
"#,
    );
}

#[test]
fn lone_synchronized_write_object() {
    example(
        "lone-synchronized-write-object",
        r#"
import java.io.ObjectOutputStream;
import java.io.Serializable;

class Saved implements Serializable {
  int value;
  private synchronized void writeObject(ObjectOutputStream out) throws java.io.IOException { // want "nothing else"
    out.defaultWriteObject();
  }
}
class Guarded implements Serializable {
  int value;
  synchronized void set(int v) { value = v; }
  private synchronized void writeObject(ObjectOutputStream out) throws java.io.IOException {
    out.defaultWriteObject();
  }
}
"#,
    );
}

#[test]
fn repeated_loop_over_collection() {
    example(
        "repeated-loop-over-collection",
        r#"
import java.util.List;

class Loops {
  void run(List<String> items, List<String> other) {
    for (String s : items) {
      a(s);
    }
    for (String s : items) { // want "already walks this collection"
      b(s);
    }
    for (String s : other) {
      b(s);
    }
  }
  void a(String s) {}
  void b(String s) {}
}
"#,
    );
}

#[test]
fn unlaunchable_main() {
    example(
        "unlaunchable-main",
        r#"
class App {
  public static void main(String args) { // want "cannot start the program"
  }
}
class Other {
  public static int main(String[] args) { // want "cannot start the program"
    return 0;
  }
}
class Fine {
  public static void main(String... args) {
  }
}
"#,
    );
}

#[test]
fn default_annotation_argument() {
    example(
        "default-annotation-argument",
        r#"
@interface Limit {
  int value() default 10;
  boolean strict() default false;
}
class Use {
  @Limit(value = 10) // want "default of the element"
  int a;
  @Limit(value = 5, strict = false) // want "default of the element"
  int b;
  @Autowired(required = true) // want "default of the element"
  Object c;
}
@interface Autowired {
  boolean required() default true;
}
"#,
    );
}

#[test]
fn this_escapes_constructor() {
    example(
        "this-leaked-during-construction",
        r#"
import java.util.List;

class Listener {
  static Listener last;
  Listener(List<Listener> all) {
    all.add(this); // want "leaves the constructor"
    last = this; // want "leaves the constructor"
    this.init();
  }
  Listener() {
    this(null);
  }
  void init() {}
}
"#,
    );
}

#[test]
fn private_method_for_inner_class() {
    example(
        "private-method-for-inner-class",
        r#"
class Outer {
  private int helper() { // want "only one nested class calls"
    return 1;
  }
  private int shared() {
    return 2;
  }
  int run() {
    return shared();
  }
  class Inner {
    int get() {
      return helper() + shared();
    }
  }
}
"#,
    );
}

#[test]
fn abstract_class_shape() {
    example(
        "abstract-class-shape",
        r#"
abstract class Helper { // want "no abstract method"
  int twice(int x) { return x * 2; }
}
abstract class Shape { // want "only abstract methods"
  abstract double area();
}
abstract class Mixed {
  abstract double area();
  double half() { return area() / 2; }
}
"#,
    );
}

#[test]
fn field_named_like_class() {
    check_only(
        "field-named-like-class",
        r#"
class Node {
  Node node; // want "named like its class"
  Node next;
}
"#,
    );
}

#[test]
fn wrapped_repeated_annotation() {
    example(
        "wrapped-repeated-annotation",
        r#"
class Use {
  @Headers({@Header("a"), @Header("b")}) // want "repeated without their container"
  void run() {}
  @Header("a")
  @Header("b")
  void other() {}
}
"#,
    );
}

#[test]
fn implicit_member_visibility() {
    check_only(
        "implicit-member-visibility",
        r#"
class Fields {
  int count; // want "no access modifier"
  private int size;
  @Inject Object service;
}
interface Constants {
  int MAX = 3;
}
"#,
    );
}

#[test]
fn singleton_class() {
    example(
        "singleton-class",
        r#"
class Registry { // want "single global instance"
  private static final Registry INSTANCE = new Registry();
  private Registry() {}
  static Registry get() { return INSTANCE; }
}
class Plain {
  private Plain() {}
  static Plain create() { return new Plain(); }
}
"#,
    );
}

#[test]
fn nullability_on_primitive() {
    example(
        "nullability-on-primitive",
        r#"
class Values {
  @Nullable int count; // want "never null"
  @Nullable Integer boxed;
  @NonNull int size() { return 0; } // want "never null"
  void set(@Nullable int value, @Nullable int[] values) {} // want "never null"
}
"#,
    );
}

#[test]
fn compare_to_without_equals() {
    example(
        "compare-to-without-equals",
        r#"
class Version implements Comparable<Version> {
  int major;
  public int compareTo(Version o) { // want "equals is not"
    return major - o.major;
  }
}
class Full implements Comparable<Full> {
  int major;
  public int compareTo(Full o) { return major - o.major; }
  public boolean equals(Object o) { return o instanceof Full f && f.major == major; }
  public int hashCode() { return major; }
}
"#,
    );
}

#[test]
fn member_order() {
    example(
        "member-order",
        r#"
class Ordered {
  static int a;
  int b;
  Ordered() {}
  void run() {}
}
class Mixed {
  void run() {}
  int late; // want "usually follow it"
}
"#,
    );
}

#[test]
fn implementation_type_in_signature() {
    example(
        "implementation-type-in-signature",
        r#"
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

class Api {
  public ArrayList<String> names() { // want "public signature"
    return new ArrayList<>();
  }
  public void put(HashMap<String, String> map) {} // want "public signature"
  public List<String> list() { return new ArrayList<>(); }
  private ArrayList<String> own() { return null; }
}
"#,
    );
}

#[test]
fn mutable_exception_field() {
    example(
        "mutable-exception-field",
        r#"
class ParseException extends Exception {
  int line; // want "can change after it is thrown"
  private final int column = 0;
}
"#,
    );
}

#[test]
fn redundant_supertype() {
    example(
        "repeated-supertype",
        r#"
import java.io.Serializable;

class Base implements Serializable {}
class Child extends Base implements Serializable {} // want "already implements"
class Plain extends Object {} // want "extends Object"
class Twice implements Runnable, Runnable { // want "named twice"
  public void run() {}
}
"#,
    );
}

#[test]
fn enumeration_implementation() {
    example(
        "legacy-enumeration-class",
        r#"
import java.util.Enumeration;

class Items implements Enumeration<String> { // want "rather than Iterator"
  public boolean hasMoreElements() { return false; }
  public String nextElement() { return null; }
}
"#,
    );
}

#[test]
fn abstract_class_naming() {
    example(
        "abstract-class-naming",
        r#"
abstract class Shape { // want "does not match"
  abstract double area();
}
abstract class AbstractShape {
  abstract double area();
}
abstract class BaseHandler {
  abstract void handle();
}
"#,
    );
}

#[test]
fn deprecation_without_doc_tag() {
    let pack = pack_with(Vec::new());
    check_example(
        &pack,
        rule("deprecation-without-doc-tag").as_ref(),
        r#"
class Old {
  /** Runs. */
  @Deprecated
  void run() {} // want "does not say why"
  /** Stops. @deprecated use halt */
  void stop() {} // want "annotation is missing"
  /** Halts. @deprecated use end */
  @Deprecated
  void halt() {}
}
"#,
    );
}

#[test]
fn deprecated_declaration() {
    example(
        "pending-removal",
        r#"
class Old {
  @Deprecated
  void run() {} // want "is deprecated"
  void stop() {}
}
"#,
    );
}

#[test]
fn deprecated_without_details() {
    example(
        "deprecated-without-details",
        r#"
class Old {
  @Deprecated // want "neither since when"
  void run() {}
  @Deprecated(since = "2.0", forRemoval = true)
  void stop() {}
}
"#,
    );
}
