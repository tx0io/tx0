mod common;

use common::project_example;

/// A tree that holds sources of the JDK declares `java.lang.Comparable` and `java.util.TreeSet`
/// again; they stay the classes of the model.
#[test]
fn tree_with_jdk_sources() {
    project_example(
        "sorted-collection-of-incomparable-type",
        &[
            (
                "jdk/java/lang/Comparable.java",
                "package java.lang;\n\npublic interface Comparable<T> {\n  int compareTo(T o);\n}\n",
            ),
            (
                "jdk/java/util/TreeSet.java",
                "package java.util;\n\npublic class TreeSet<E> {\n  public TreeSet() {}\n}\n",
            ),
            ("src/a/Item.java", "package a;\n\npublic class Item {}\n"),
            (
                "src/a/Rank.java",
                "package a;\n\npublic class Rank implements Comparable<Rank> {\n  public int compareTo(Rank o) { return 0; }\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.Item;
import a.Rank;
import java.util.*;

class Use {
  Set<Item> items = new TreeSet<>(); // want "`TreeSet` sorts its elements by natural order, but `Item` does not implement `Comparable`"
  Set<Rank> ranks = new TreeSet<>();
}
"#,
            ),
        ],
    );
}

#[test]
fn sorted_collection_of_incomparable_type() {
    project_example(
        "sorted-collection-of-incomparable-type",
        &[
            ("src/a/Item.java", "package a;\n\npublic class Item {\n  public String name;\n}\n"),
            (
                "src/a/Rank.java",
                "package a;\n\npublic class Rank implements Comparable<Rank> {\n  public int compareTo(Rank o) { return 0; }\n}\n",
            ),
            ("src/a/Shape.java", "package a;\n\npublic class Shape {}\n"),
            (
                "src/a/Circle.java",
                "package a;\n\npublic class Circle extends Shape implements Comparable<Circle> {\n  public int compareTo(Circle o) { return 0; }\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.Item;
import a.Rank;
import a.Shape;
import java.util.*;

class Use {
  private final Set<Item> items = new TreeSet<>(); // want "`TreeSet` sorts its elements by natural order, but `Item` does not implement `Comparable`"
  private final Map<Item, String> names = new TreeMap<Item, String>(); // want "`TreeMap` sorts its keys by natural order, but `Item` does not implement `Comparable`"
  private final Set<Rank> ranks = new TreeSet<>();
  private final Set<Item> sorted = new TreeSet<>(Comparator.comparing(i -> i.name));
  private final Set<Shape> shapes = new TreeSet<>();
  private final Set<Item> hashed = new HashSet<>();

  void fill() {
    Queue<Item> queue;
    queue = new PriorityQueue<>(); // want "`PriorityQueue` sorts its elements by natural order, but `Item` does not implement `Comparable`"
  }
}
"#,
            ),
        ],
    );
}

#[test]
fn hashed_key_without_hash_code() {
    project_example(
        "hashed-key-without-hash-code",
        &[
            (
                "src/a/Point.java",
                "package a;\n\npublic class Point {\n  public int x;\n  @Override\n  public boolean equals(Object o) { return o instanceof Point p && p.x == x; }\n}\n",
            ),
            (
                "src/a/Hashed.java",
                "package a;\n\npublic class Hashed {\n  @Override\n  public boolean equals(Object o) { return false; }\n  @Override\n  public int hashCode() { return 1; }\n}\n",
            ),
            ("src/a/Plain.java", "package a;\n\npublic class Plain {}\n"),
            (
                "src/b/Use.java",
                r#"package b;

import a.*;
import java.util.*;

class Use {
  Set<Point> points = new HashSet<>(); // want "`Point` redefines `equals` but not `hashCode`, so `HashSet` loses track of equal elements"
  Map<Point, String> labels = new HashMap<Point, String>(); // want "`Point` redefines `equals` but not `hashCode`, so `HashMap` loses track of equal keys"
  Set<Hashed> hashed = new HashSet<>();
  Set<Plain> plain = new HashSet<>();
  Set<Point> sorted = new TreeSet<>();
}
"#,
            ),
        ],
    );
}

#[test]
fn lookup_of_unrelated_type() {
    project_example(
        "lookup-of-unrelated-type",
        &[
            ("src/a/Order.java", "package a;\n\npublic class Order {}\n"),
            (
                "src/a/Customer.java",
                "package a;\n\npublic class Customer {\n  public java.util.List<Order> orders() { return null; }\n}\n",
            ),
            ("src/a/Named.java", "package a;\n\npublic interface Named {}\n"),
            ("src/a/Special.java", "package a;\n\npublic class Special extends Order {}\n"),
            (
                "src/b/Use.java",
                r#"package b;

import a.*;
import java.util.*;

class Use {
  private final Map<Order, Integer> counts = new HashMap<>();

  boolean cached(Set<Entry> entries, Key key) {
    return entries.contains(key);
  }

  boolean has(Customer c, List<Order> orders, Named n, Special s) {
    if (c.orders().contains(c)) { // want "a `Customer` can never equal an element of type `Order`, so `contains` finds nothing"
      return true;
    }
    Integer k = counts.get(c); // want "a `Customer` can never equal an element of type `Order`, so `get` finds nothing"
    return orders.contains(n) || orders.contains(s) || orders.remove(0) != null || orders.indexOf("x") > 0; // want "a `String` can never equal an element of type `Order`, so `indexOf` finds nothing"
  }
}
"#,
            ),
        ],
    );
}

#[test]
fn remove_by_index_on_small_number_list() {
    project_example(
        "remove-by-index-on-small-number-list",
        &[
            (
                "src/a/Store.java",
                "package a;\n\nimport java.util.List;\n\npublic class Store {\n  public List<Short> ids;\n  public List<Integer> counts;\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.Store;

class Use {
  void drop(Store store, short id, int count) {
    store.ids.remove(id); // want "this `short` widens to an index, so `remove` drops a position of the `List<Short>`, not the value"
    store.ids.remove(Short.valueOf(id));
    store.counts.remove(count);
  }
}
"#,
            ),
        ],
    );
}

#[test]
fn write_object_of_non_serializable_type() {
    project_example(
        "write-object-of-non-serializable-type",
        &[
            ("src/a/Session.java", "package a;\n\npublic final class Session {}\n"),
            ("src/a/Token.java", "package a;\n\npublic class Token implements java.io.Serializable {}\n"),
            ("src/a/Base.java", "package a;\n\npublic class Base {}\n"),
            ("src/a/Plain.java", "package a;\n\npublic class Plain {}\n"),
            (
                "src/a/Child.java",
                "package a;\n\npublic class Child extends Base implements java.io.Serializable {}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.*;
import java.io.*;

class Use {
  void save(ObjectOutputStream out, Session s, Token t, Base b, Plain p) throws IOException {
    out.writeObject(s); // want "`Session` does not implement `Serializable`, so `writeObject` throws"
    out.writeObject(t);
    out.writeObject(b);
    out.writeObject(p); // want "`Plain` does not implement `Serializable`, so `writeObject` throws"
    out.writeObject(p instanceof Serializable ? p : null);
    if (p instanceof Serializable) {
      out.writeObject(p);
    }
  }
}
"#,
            ),
        ],
    );
}

#[test]
fn field_breaks_serialization() {
    project_example(
        "field-breaks-serialization",
        &[
            ("src/a/Connection.java", "package a;\n\npublic final class Connection {}\n"),
            (
                "src/a/Value.java",
                "package a;\n\npublic final class Value implements java.io.Serializable {}\n",
            ),
            (
                "src/b/Holder.java",
                r#"package b;

import a.Connection;
import a.Value;
import java.io.Serializable;
import java.util.Optional;

class Holder implements Serializable {
  private Connection connection; // want "`Holder` is serializable, but its field `connection` holds a `Connection`, which is not"
  private Optional<String> name; // want "`Holder` is serializable, but its field `name` holds a `Optional`, which is not"
  private transient Connection cached;
  private static Connection shared;
  private Value value;
  private Object anything;
}

class Failure extends RuntimeException {
  private static final long serialVersionUID = 1L;
  private final Connection source; // want "`Failure` is serializable, but its field `source` holds a `Connection`, which is not"

  Failure(Connection source) {
    this.source = source;
  }
}

class Inherited extends RuntimeException {
  private final Connection source;

  Inherited(Connection source) {
    this.source = source;
  }
}

class Custom implements Serializable {
  private Connection connection;

  private void writeObject(java.io.ObjectOutputStream out) {}
}
"#,
            ),
        ],
    );
}

#[test]
fn unreadable_serialized_subclass() {
    project_example(
        "unreadable-serialized-subclass",
        &[
            ("src/a/Base.java", "package a;\n\npublic class Base {\n  public Base(int x) {}\n}\n"),
            (
                "src/a/Open.java",
                "package a;\n\npublic class Open {\n  public Open() {}\n  public Open(int x) {}\n}\n",
            ),
            ("src/a/Implicit.java", "package a;\n\npublic class Implicit {}\n"),
            (
                "src/b/Use.java",
                r#"package b;

import a.*;
import java.io.Serializable;

class Record1 extends Base implements Serializable { // want "`Record1` is serializable, but its superclass `Base` is not and has no usable constructor without parameters"
  Record1() {
    super(1);
  }
}

class Record2 extends Open implements Serializable {}

class Record3 extends Implicit implements Serializable {}
"#,
            ),
        ],
    );
}

#[test]
fn subclass_fields_ignored_by_equals() {
    project_example(
        "subclass-fields-ignored-by-equals",
        &[
            (
                "src/a/Point.java",
                "package a;\n\npublic class Point {\n  protected int x;\n  @Override\n  public boolean equals(Object o) { return o instanceof Point p && p.x == x; }\n  @Override\n  public int hashCode() { return x; }\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.Point;

class ColorPoint extends Point { // want "`ColorPoint` adds `color` but inherits `equals` from `Point`, which ignores them"
  private String color;
}

class Labeled extends Point {
  private String label;

  @Override
  public boolean equals(Object o) { return super.equals(o); }
}

class Marked extends Point {
  private static int count;
  private transient int cache;
}
"#,
            ),
        ],
    );
}

#[test]
fn compare_to_without_equals() {
    project_example(
        "compare-to-without-equals",
        &[
            ("src/a/Base.java", "package a;\n\npublic class Base {}\n"),
            (
                "src/a/WithEquals.java",
                "package a;\n\npublic class WithEquals {\n  @Override\n  public boolean equals(Object o) { return false; }\n  @Override\n  public int hashCode() { return 0; }\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.*;

class Version extends Base implements Comparable<Version> {
  int major;

  public int compareTo(Version o) { // want "`Version` orders its objects with `compareTo`, but keeps the identity `equals` of `Object`"
    return Integer.compare(major, o.major);
  }
}

class Tag extends WithEquals implements Comparable<Tag> {
  public int compareTo(Tag o) { return 0; }
}

class Free {
  public int compareTo(Free o) { return 0; }
}
"#,
            ),
        ],
    );
}

#[test]
fn method_misses_override() {
    project_example(
        "method-misses-override",
        &[
            (
                "src/a/Job.java",
                "package a;\n\nimport java.util.Date;\n\npublic class Job {\n  public void schedule(Date when) {}\n  void reset() {}\n  protected void run() {}\n}\n",
            ),
            (
                "src/b/Nightly.java",
                r#"package b;

import a.Job;
import java.sql.Date;

class Nightly extends Job {
  public void schedule(Date when) {} // want "`schedule` takes a `java.sql.Date` where `a.Job.schedule` takes a `java.util.Date`, so it does not override it"

  void reset() {} // want "`reset` does not override `Job.reset`, which is package-private in `a`"

  protected void run() {}
}
"#,
            ),
            ("src/a/Same.java", "package a;\n\npublic class Same extends Job {\n  void reset() {}\n}\n"),
            (
                "src/c/Maps.java",
                "package c;\n\npublic class Maps {\n  public static class Builder {\n    public Builder combine(Builder other) { return this; }\n  }\n}\n",
            ),
            (
                "src/c/SortedMaps.java",
                "package c;\n\npublic class SortedMaps {\n  public static class Builder extends Maps.Builder {\n    public Builder combine(SortedMaps.Builder other) { return this; }\n    private void readObject(java.io.ObjectInputStream in) {}\n  }\n}\n",
            ),
        ],
    );
}

#[test]
fn override_drops_synchronized() {
    project_example(
        "override-drops-synchronized",
        &[
            (
                "src/a/Counter.java",
                "package a;\n\npublic class Counter {\n  protected int n;\n  public synchronized void add() { n++; }\n  public synchronized int get() { return n; }\n}\n",
            ),
            (
                "src/b/Fast.java",
                r#"package b;

import a.Counter;

class Fast extends Counter {
  @Override
  public void add() { // want "`add` overrides the `synchronized` `Counter.add` without taking the lock"
    n += 2;
  }

  @Override
  public synchronized int get() { return n; }
}

class Delegating extends Counter {
  @Override
  public void add() {
    super.add();
  }
}
"#,
            ),
        ],
    );
}

#[test]
fn stream_without_bulk_override() {
    project_example(
        "stream-without-bulk-override",
        &[
            ("src/a/Base.java", "package a;\n\npublic abstract class Base extends java.io.OutputStream {}\n"),
            (
                "src/b/Use.java",
                r#"package b;

import a.Base;
import java.io.*;

class Counting extends Base {
  int count;

  @Override
  public void write(int b) { // want "`Counting` overrides `write` of `OutputStream` one byte at a time, but not `write(byte[], int, int)`"
    count++;
  }
}

class Upper extends FilterInputStream {
  Upper(InputStream in) {
    super(in);
  }

  @Override
  public int read() throws IOException { // want "`Upper` overrides `read` of `FilterInputStream` one byte at a time, but not `read(byte[], int, int)`"
    return Character.toUpperCase(super.read());
  }
}

class Bulk extends OutputStream {
  @Override
  public void write(int b) {}

  @Override
  public void write(byte[] b, int off, int len) {}
}
"#,
            ),
        ],
    );
}

#[test]
fn interface_repeated_from_supertype() {
    project_example(
        "interface-repeated-from-supertype",
        &[
            (
                "src/a/Base.java",
                "package a;\n\npublic class Base implements java.io.Closeable {\n  public void close() {}\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.Base;
import java.io.Closeable;
import java.util.*;

class Repo extends Base implements Closeable {} // want "`Repo` names `Closeable`, which `Base` already brings"

abstract class Items implements List<String>, Collection<String> {} // want "`Items` names `Collection`, which `List` already brings"

class Fine extends Base implements Runnable {
  public void run() {}
}
"#,
            ),
        ],
    );
}

#[test]
fn interface_mirrors_java_util_function() {
    project_example(
        "interface-mirrors-java-util-function",
        &[(
            "src/a/Fns.java",
            r#"package a;

interface Mapper<A, B> { // want "`Mapper` has the shape of `java.util.function.Function`"
  B map(A a);
}

interface Check<T> { // want "`Check` has the shape of `java.util.function.Predicate`"
  boolean ok(T t);
}

interface Source<T> { // want "`Source` has the shape of `java.util.function.Supplier`"
  T next();
}

interface Parser {
  int parse(String s);
}

interface Rich<T> {
  T get();
  default T orNull() { return get(); }
}
"#,
        )],
    );
}

#[test]
fn static_call_names_subtype() {
    project_example(
        "static-call-names-subtype",
        &[
            (
                "src/a/Parent.java",
                "package a;\n\npublic class Parent {\n  public static Parent create() { return new Parent(); }\n  public void hello() {}\n}\n",
            ),
            (
                "src/a/Child.java",
                "package a;\n\npublic class Child extends Parent {\n  public static Child build() { return new Child(); }\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.Child;
import a.Parent;

class Use {
  void make() {
    Child.create(); // want "`create` is a static method of `Parent`, called here through `Child`"
    Child.build();
    Parent.create();
  }
}
"#,
            ),
        ],
    );
}

#[test]
fn inherited_call_shadows_outer_method() {
    project_example(
        "inherited-call-shadows-outer-method",
        &[
            ("src/a/Task.java", "package a;\n\npublic class Task {\n  protected void refresh() {}\n}\n"),
            (
                "src/b/Screen.java",
                r#"package b;

import a.Task;

class Screen {
  void refresh() {}

  void other() {}

  class Updater extends Task {
    void tick() {
      refresh(); // want "`refresh` here calls the method inherited from `Task`, not the one of the enclosing class"
      other();
    }
  }
}
"#,
            ),
        ],
    );
}

#[test]
fn type_named_like_its_supertype() {
    project_example(
        "type-named-like-its-supertype",
        &[
            ("src/a/Message.java", "package a;\n\npublic class Message {}\n"),
            (
                "src/b/Message.java",
                "package b;\n\npublic class Message extends a.Message {} // want \"`Message` has the simple name of its supertype `a.Message`\"\n",
            ),
            ("src/b/Note.java", "package b;\n\npublic class Note extends a.Message {}\n"),
        ],
    );
}

#[test]
fn deep_class_hierarchy() {
    project_example(
        "deep-class-hierarchy",
        &[(
            "src/a/Chain.java",
            r#"package a;

class L1 {}
class L2 extends L1 {}
class L3 extends L2 {}
class L4 extends L3 {}
class L5 extends L4 {}
class L6 extends L5 {}
class L7 extends L6 {} // want "`L7` has 6 superclasses above it, more than 5"
"#,
        )],
    );
}

#[test]
fn obsolete_api_call() {
    project_example(
        "obsolete-api-call",
        &[
            (
                "src/a/Api.java",
                "package a;\n\npublic class Api {\n  @Deprecated\n  public static void old() {}\n  public static void fresh() {}\n  @Deprecated\n  public void legacy(int x) {}\n  public void legacy(String s) {}\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.Api;

class Use {
  void call() {
    Api.old(); // want "`Api.old` is deprecated"
    Api.fresh();
    Api api = new Api();
    api.legacy(1);
  }
}
"#,
            ),
        ],
    );
}

#[test]
fn call_of_method_marked_for_removal() {
    project_example(
        "call-of-method-marked-for-removal",
        &[
            (
                "src/a/Api.java",
                "package a;\n\npublic class Api {\n  @Deprecated(forRemoval = true)\n  public static void gone() {}\n  @Deprecated\n  public static void old() {}\n}\n",
            ),
            (
                "src/b/Use.java",
                r#"package b;

import a.Api;

class Use {
  void call() {
    Api.gone(); // want "`Api.gone` is marked for removal"
    Api.old();
  }
}
"#,
            ),
        ],
    );
}
