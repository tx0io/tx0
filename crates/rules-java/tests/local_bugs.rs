//! The rules on bugs that one file shows: values out of range, loops that never run or
//! never end, collections, streams, nulls and broken contracts.

mod common;

use common::example;

#[test]
fn zero_divisor() {
    example(
        "zero-divisor",
        r#"
class Ratio {
  int split(int total, long big, double share) {
    int a = total / 0; // want "the divisor is 0"
    long b = big % 0; // want "the divisor is 0"
    total /= 0; // want "the divisor is 0"
    double c = share / 0;
    int d = total / 1;
    return a + (int) b + (int) c + d;
  }
}
"#,
    );
}

#[test]
fn unconditional_self_call() {
    example(
        "unconditional-self-call",
        r#"
import java.util.List;

class Wrapper {
  private final List<String> items;

  Wrapper(List<String> items) {
    this.items = items;
  }

  int size() {
    return size(); // want "starts the method over"
  }

  boolean isEmpty() {
    String note = describe();
    return this.isEmpty(); // want "starts the method over"
  }

  static int depth(int n) {
    return Wrapper.depth(n); // want "starts the method over"
  }

  int count(int n) {
    if (n == 0) {
      return 0;
    }
    return count(n - 1);
  }

  int total() {
    return items.isEmpty() ? 0 : total();
  }

  String describe() {
    return items.toString();
  }

  int find(String key) {
    return find(key, 0);
  }

  int find(String key, int from) {
    return items.indexOf(key) + from;
  }
}
"#,
    );
}

#[test]
fn loop_condition_never_changes() {
    example(
        "frozen-loop-condition",
        r#"
class Counter {
  int sum(int n, int[] values) {
    int total = 0;
    int i = 0;
    while (i < n) { // want "reads only `i`, `n`, which this loop never changes"
      total += values[0];
    }
    for (int j = 0; j < n; total++) { // want "reads only `j`, `n`"
      total += j;
    }
    for (int k = 0; k < n; k++) {
      total += k;
    }
    int m = 0;
    while (m < n) {
      if (values[m] > 0) {
        break;
      }
    }
    while (total < n) {
      total = total + values.length;
    }
    while (values.length > n) {
      total++;
    }
    return total;
  }
}
"#,
    );
}

#[test]
fn loop_never_entered() {
    example(
        "loop-never-entered",
        r#"
class Steps {
  void run(int n) {
    for (int i = 10; i < 5; i++) { // want "`i < 5` is false for the starting value"
      System.out.println(i);
    }
    for (int i = 0; 3 < i; i++) { // want "`3 < i` is false"
      System.out.println(i);
    }
    for (int i = 10; i > 0; i--) {
      System.out.println(i);
    }
    for (int i = 0; i < n; i++) {
      System.out.println(i);
    }
  }
}
"#,
    );
}

#[test]
fn jdbc_index_zero() {
    example(
        "jdbc-index-zero",
        r#"
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;

class Users {
  String load(PreparedStatement statement, ResultSet rows, String name) throws SQLException {
    statement.setString(0, name); // want "JDBC indexes start at 1, so index 0"
    statement.setString(1, name);
    String first = rows.getString(0); // want "index 0 throws"
    String second = rows.getString(1);
    String third = rows.getString("name");
    return first + second + third;
  }
}
"#,
    );
}

#[test]
fn out_of_range_date_field() {
    example(
        "out-of-range-date-field",
        r#"
import java.time.LocalDate;
import java.time.LocalTime;
import java.util.Calendar;

class Dates {
  void set(Calendar calendar) {
    calendar.set(Calendar.MONTH, 12); // want "`Calendar.MONTH` runs from 0 to 11, not 12"
    calendar.set(Calendar.MONTH, 11);
    calendar.set(Calendar.HOUR_OF_DAY, 24); // want "runs from 0 to 23, not 24"
    LocalDate a = LocalDate.of(2024, 13, 1); // want "the month runs from 1 to 12, not 13"
    LocalDate b = LocalDate.of(2024, 12, 31);
    LocalTime c = LocalTime.of(10, 60); // want "the minute runs from 0 to 59, not 60"
    LocalTime d = LocalTime.of(23, 59);
  }
}
"#,
    );
}

#[test]
fn unsupported_temporal_unit() {
    example(
        "invalid-chrono-unit",
        r#"
import java.time.Duration;
import java.time.Instant;
import java.time.LocalDate;
import java.time.temporal.ChronoUnit;

class Times {
  void shift(Instant start, Duration timeout, LocalDate day) {
    Instant a = start.plus(1, ChronoUnit.MONTHS); // want "an `Instant` does not support `ChronoUnit.MONTHS`"
    Instant b = start.plus(1, ChronoUnit.DAYS);
    Instant c = Instant.now().truncatedTo(ChronoUnit.YEARS); // want "does not support `ChronoUnit.YEARS`"
    long d = timeout.get(ChronoUnit.MILLIS); // want "`Duration.get` does not support `ChronoUnit.MILLIS`"
    long e = timeout.get(ChronoUnit.SECONDS);
    Duration f = Duration.of(2, ChronoUnit.WEEKS); // want "`Duration.of` does not support"
    LocalDate g = day.plus(3, ChronoUnit.HOURS); // want "a `LocalDate` does not support `ChronoUnit.HOURS`"
    LocalDate h = day.plus(3, ChronoUnit.WEEKS);
  }
}
"#,
    );
}

#[test]
fn duration_unit_mismatch() {
    example(
        "duration-unit-mismatch",
        r#"
import java.time.Duration;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

class Timer {
  void plan(ScheduledExecutorService executor, Runnable task, Duration delay) throws Exception {
    executor.schedule(task, delay.toMillis(), TimeUnit.SECONDS); // want "comes from `toMillis()` but is read as `TimeUnit.SECONDS`"
    executor.schedule(task, delay.toMillis(), TimeUnit.MILLISECONDS);
    executor.awaitTermination(delay.getSeconds(), TimeUnit.SECONDS);
    executor.awaitTermination(delay.toNanos(), TimeUnit.MICROSECONDS); // want "read as `TimeUnit.MICROSECONDS`"
  }
}
"#,
    );
}

#[test]
fn arithmetic_comparator() {
    example(
        "arithmetic-comparator",
        r#"
import java.util.List;
import java.util.Optional;
import java.util.TreeSet;

class Ranking {
  void order(List<Integer> scores) {
    Optional<Integer> best = scores.stream().max(Integer::max); // want "`Integer::max` returns a number, not an order"
    scores.sort(Math::min); // want "`Math::min` returns a number"
    TreeSet<Integer> set = new TreeSet<>(Integer::sum); // want "`Integer::sum` returns a number"
    Optional<Integer> fine = scores.stream().max(Integer::compare);
    Optional<Integer> total = scores.stream().reduce(Integer::sum);
  }
}
"#,
    );
}

#[test]
fn identity_map_value_key() {
    example(
        "identity-map-value-key",
        r#"
import java.util.IdentityHashMap;
import java.util.Map;

class Registry {
  Map<Integer, String> byId = new IdentityHashMap<>(); // want "keys of type `Integer` are compared by identity"
  Map<String, String> byName = new IdentityHashMap<String, String>(); // want "keys of type `String`"
  Map<Object, String> byObject = new IdentityHashMap<>();
}
"#,
    );
}

#[test]
fn mask_with_zero() {
    example(
        "mask-with-zero",
        r#"
class Flags {
  int clear(int flags, long bits) {
    int a = flags & 0; // want "`flags & 0` masks with 0"
    flags &= 0; // want "masks with 0"
    long b = 0 & bits; // want "masks with 0"
    int c = flags & 1;
    int d = flags | 0;
    return a + (int) b + c + d;
  }
}
"#,
    );
}

#[test]
fn equals_crossed_fields() {
    example(
        "equals-swapped-fields",
        r#"
import java.util.Objects;

class Box {
  int width;
  int height;
  String label;
  String title;

  @Override
  public boolean equals(Object o) {
    if (!(o instanceof Box)) {
      return false;
    }
    Box other = (Box) o;
    return width == other.height // want "`width` of this object is compared with `height` of the other"
        && height == other.height
        && Objects.equals(label, other.title) // want "`label` of this object is compared with `title`"
        && title.equals(other.title);
  }
}

class Pair {
  Object first;
  Object second;

  @Override
  public boolean equals(Object o) {
    Pair p = (Pair) o;
    return first == p.first && second == p.second || first == p.second && second == p.first;
  }
}
"#,
    );
}

#[test]
fn hash_field_not_in_equals() {
    example(
        "hash-field-not-in-equals",
        r#"
import java.util.Objects;

class Point {
  int x;
  int y;
  String name;
  private int hash;

  @Override
  public boolean equals(Object o) {
    Point p = (Point) o;
    return x == p.x && getName().equals(p.getName());
  }

  @Override
  public int hashCode() {
    int h = hash;
    if (h == 0) {
      h = Objects.hash(x, y, name); // want "`hashCode` reads `y`, which `equals` does not compare"
      hash = h;
    }
    return h;
  }

  String getName() {
    return name;
  }
}
"#,
    );
}

#[test]
fn incomplete_copy_constructor() {
    example(
        "incomplete-copy-constructor",
        r#"
class Settings {
  private String host;
  private int port;
  private boolean secure;
  private static int created;
  private final int version = 1;

  Settings(Settings other) { // want "does not copy `secure`"
    this.host = other.host;
    this.port = other.port;
  }

  Settings(Settings other, int port) {
    this.host = other.host;
    this.port = port;
  }
}

class Profile {
  private String name;
  private int age;

  Profile(Profile other) {
    copy(other);
  }

  void copy(Profile other) {
    name = other.name;
    age = other.age;
  }
}
"#,
    );
}

#[test]
fn unproxied_annotation() {
    example(
        "unproxied-annotation",
        r#"
import org.springframework.scheduling.annotation.Async;
import org.springframework.transaction.annotation.Transactional;

class Orders {
  @Transactional // want "`@Transactional` has no effect on a private method"
  private void save() {}

  @Async // want "`@Async` has no effect on a static method"
  static void notifyAll(String message) {}

  @Transactional
  public void place() {}
}
"#,
    );
}

#[test]
fn unknown_path_variable() {
    example(
        "unknown-path-variable",
        r#"
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestMapping;
import java.util.Map;

@RequestMapping("/orgs/{org}")
class Users {
  @GetMapping("/users/{id}")
  String one(@PathVariable("userId") long id) { // want "has no variable `{userId}`"
    return "";
  }

  @GetMapping("/users/{id}/items/{item:[0-9]+}")
  String item(@PathVariable long id, @PathVariable("item") String item, @PathVariable String org) {
    return "";
  }

  @GetMapping(path = "/teams/{team}")
  String team(@PathVariable String name) { // want "has no variable `{name}`"
    return "";
  }

  @GetMapping("/all/{a}/{b}")
  String all(@PathVariable Map<String, String> vars) {
    return "";
  }
}
"#,
    );
}

#[test]
fn append_object_stream() {
    example(
        "append-object-stream",
        r#"
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.ObjectOutputStream;

class Journal {
  void write(String path, Object entry) throws IOException {
    ObjectOutputStream a = new ObjectOutputStream(new FileOutputStream(path, true)); // want "this stream appends to a file"
    FileOutputStream file = new FileOutputStream(path, true);
    ObjectOutputStream b = new ObjectOutputStream(file); // want "this stream appends to a file"
    ObjectOutputStream c = new ObjectOutputStream(new FileOutputStream(path));
  }
}
"#,
    );
}

#[test]
fn out_of_range_comparison() {
    example(
        "out-of-range-comparison",
        r#"
class Bytes {
  boolean check(byte b, byte[] data, char c, short s) {
    boolean x = b == 0xFF; // want "a `byte` runs from -128 to 127, so `b == 0xFF` never changes"
    boolean y = data[0] == 200; // want "a `byte` runs from -128 to 127"
    boolean z = c == -1; // want "a `char` runs from 0 to 65535"
    boolean w = s > 40000; // want "a `short` runs"
    boolean fine = b == -1 || (b & 0xFF) == 0xFF || c >= 0 || data[1] == 127;
    return x || y || z || w || fine;
  }
}
"#,
    );
}

#[test]
fn sign_extended_byte() {
    example(
        "sign-extended-byte",
        r#"
class Decoder {
  int read(byte[] data, byte low) {
    int a = (data[0] << 8) | data[1]; // want "`data[1]` is a signed byte"
    int b = ((data[0] & 0xFF) << 8) | (data[1] & 0xFF);
    int c = (data[2] << 8) | low; // want "`low` is a signed byte"
    int d = data[0] | data[1];
    return a + b + c + d;
  }
}
"#,
    );
}

#[test]
fn mixed_box_conditional() {
    example(
        "mixed-box-conditional",
        r#"
class Values {
  Object pick(boolean flag, Integer count, Double ratio, Integer other) {
    Object a = flag ? count : ratio; // want "`Integer` and `Double` branches are unboxed"
    Object b = flag ? count : other;
    Object c = flag ? (Object) count : ratio;
    return a == null ? b : c;
  }
}
"#,
    );
}

#[test]
fn remove_in_ascending_loop() {
    example(
        "index-removal-skips-element",
        r#"
import java.util.List;

class Cleaner {
  void clean(List<String> names) {
    for (int i = 0; i < names.size(); i++) {
      if (names.get(i).isEmpty()) {
        names.remove(i); // want "the next element moves to the current index"
      }
    }
    for (int i = 0; i < names.size(); i++) {
      if (names.get(i).isEmpty()) {
        names.remove(i);
        i--;
      }
    }
    for (int i = 0; i < names.size(); i++) {
      if (names.get(i).isBlank()) {
        names.remove(i);
        break;
      }
    }
  }
}
"#,
    );
}

#[test]
fn immutable_collection_mutation() {
    example(
        "immutable-collection-mutation",
        r#"
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;

class Lists {
  void change(String name) {
    List<String> names = List.of("a", "b");
    names.add(name); // want "comes from `List.of`, which does not allow this change"
    List<String> fixed = Arrays.asList("a", "b");
    fixed.set(0, name);
    fixed.remove(name); // want "comes from `Arrays.asList`"
    Map<String, Integer> empty = Collections.emptyMap();
    empty.put(name, 1); // want "comes from `Collections.emptyMap`"
    List<String> later = Collections.emptyList();
    later = new ArrayList<>();
    later.add(name);
  }
}
"#,
    );
}

#[test]
fn reused_stream() {
    example(
        "reused-stream",
        r#"
import java.util.List;
import java.util.stream.Stream;

class Report {
  long show(List<String> lines, boolean flag) {
    Stream<String> words = lines.stream();
    long n = words.count();
    words.forEach(System.out::println); // want "this stream was already operated on"
    var each = lines.stream();
    each.filter(String::isEmpty);
    long m = each.count(); // want "already operated on"
    Stream<String> once = lines.stream().parallel();
    once.parallel();
    long k = once.count();
    Stream<String> branch = lines.stream();
    if (flag) {
      branch.forEach(System.out::println);
    } else {
      k += branch.count();
    }
    return n + m + k;
  }

  long first(List<String> lines, boolean single) {
    Stream<String> found = lines.stream();
    if (single) {
      return found.findAny().map(String::length).orElse(0);
    }
    return found.count();
  }
}
"#,
    );
}

#[test]
fn dereference_of_null() {
    example(
        "dereference-of-null",
        r#"
class Names {
  String show(String name, String other) {
    if (name == null) {
      return "missing " + name.trim(); // want "`name` is null here"
    }
    boolean a = other == null && other.isEmpty(); // want "`other` is null here"
    boolean b = other != null || other.isBlank(); // want "`other` is null here"
    if (other != null) {
      return other.trim();
    } else {
      System.out.println(other.length()); // want "`other` is null here"
    }
    if (name == null) {
      name = "";
      return name.trim();
    }
    boolean c = name != null && name.isEmpty();
    return a || b || c ? "" : name;
  }
}
"#,
    );
}

#[test]
fn invisible_annotation_lookup() {
    example(
        "invisible-annotation-lookup",
        r#"
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Method;

class Scanner {
  @interface Marker {}

  @Retention(RetentionPolicy.RUNTIME)
  @interface Visible {}

  boolean scan(Method method) {
    boolean a = method.isAnnotationPresent(Override.class); // want "`@Override` is not retained at run time"
    boolean b = method.getAnnotation(Marker.class) != null; // want "`@Marker` is not retained"
    boolean c = method.isAnnotationPresent(Visible.class);
    boolean d = method.isAnnotationPresent(Deprecated.class);
    return a || b || c || d;
  }
}
"#,
    );
}

#[test]
fn reassigned_lock_field() {
    example(
        "reassigned-lock-field",
        r#"
class Cache {
  private Object lock = new Object();
  private Object guard;
  private final Object fixed = new Object();
  private int size;

  Cache() {
    guard = new Object();
  }

  void reset() {
    lock = new Object();
  }

  void add() {
    synchronized (lock) { // want "`lock` is assigned elsewhere"
      size++;
    }
    synchronized (guard) {
      size++;
    }
    synchronized (fixed) {
      size++;
    }
  }
}
"#,
    );
}
