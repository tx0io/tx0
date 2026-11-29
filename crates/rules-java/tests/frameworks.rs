//! The rules on framework and test code, concurrency contracts and API results.

mod common;

use common::example;

#[test]
fn spring_handler_signature() {
    example(
        "spring-callback-shape",
        r#"
import java.util.concurrent.CompletableFuture;
import org.springframework.context.event.EventListener;
import org.springframework.scheduling.annotation.Async;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.web.bind.annotation.InitBinder;

class Jobs {
  @Scheduled(fixedRate = 1000)
  void tick(int count) {} // want "without arguments"

  @Scheduled(fixedRate = 1000)
  void run() {}

  @EventListener
  void on(Object event, String extra) {} // want "at most the event"

  @InitBinder
  boolean bind(Object binder) { // want "must return `void`"
    return true;
  }

  @Async
  String load() { // want "only through a `Future`"
    return "";
  }

  @Async
  CompletableFuture<String> fetch() {
    return null;
  }
}
"#,
    );
}

#[test]
fn cache_put_and_cacheable() {
    example(
        "cache-put-and-cacheable",
        r#"
import org.springframework.cache.annotation.CachePut;
import org.springframework.cache.annotation.Cacheable;

class Users {
  @Cacheable("users")
  @CachePut("users") // want "contradict each other"
  Object find(String id) {
    return id;
  }

  @Cacheable("users")
  Object load(String id) {
    return id;
  }
}
"#,
    );
}

#[test]
fn static_member_annotation() {
    example(
        "static-member-annotation",
        r#"
import javax.validation.constraints.NotNull;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Value;

class Service {
  @Autowired // want "`@Autowired` is ignored on a static member"
  private static Object repository;

  @Value("${name}") // want "`@Value` is ignored"
  static String name;

  @NotNull // want "`@NotNull` is ignored"
  static String code;

  @Autowired
  private Object other;
}
"#,
    );
    // `@NotNull` of a nullness checker is valid on a static field.
    example(
        "static-member-annotation",
        "
import org.example.annotations.NotNull;

class Holder {
  @NotNull
  private static final Object LOCK = new Object();
}
",
    );
}

#[test]
fn final_proxied_class() {
    example(
        "final-proxied-class",
        r#"
import javax.persistence.Entity;
import org.springframework.context.annotation.Configuration;

@Configuration
final class AppConfig {} // want "cannot be final"

@Configuration(proxyBeanMethods = false)
final class LiteConfig {}

@Entity
class Order {
  public final long total() { // want "cannot be intercepted"
    return 0;
  }

  private final long hidden() {
    return 0;
  }
}
"#,
    );
}

#[test]
fn same_value_assertion() {
    example(
        "same-value-assertion",
        r#"
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.assertj.core.api.Assertions.assertThat;

class CalcTest {
  void check(int result, int expected) {
    assertEquals(result, result); // want "both sides of this assertion are the same expression"
    assertThat(result).isEqualTo(result); // want "both sides"
    assertEquals(expected, result);
    assertEquals(1, 1);
  }
}
"#,
    );
}

#[test]
fn unfinished_test_check() {
    example(
        "unfinished-test-check",
        r#"
import static org.assertj.core.api.Assertions.assertThat;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

import java.util.List;

class UserTest {
  void check(List<String> users, boolean active) {
    assertThat(active); // want "checks nothing until"
    when(users.get(0)); // want "this stubbing does nothing"
    verify(users); // want "this verifies nothing"
    assertThat(active).isTrue();
    when(users.get(0)).thenReturn("a");
    verify(users).clear();
  }
}
"#,
    );
}

#[test]
fn assertion_type_mismatch() {
    example(
        "assertion-type-mismatch",
        r#"
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.assertj.core.api.Assertions.assertThat;

class CountTest {
  void check(int count, String name, Integer boxed) {
    assertEquals("42", count); // want "never equal"
    assertThat(name).isEqualTo(5); // want "never equal"
    assertEquals("message", 42, count);
    assertEquals(42, count);
    assertEquals("a", name);
    assertEquals(1, boxed);
  }
}
"#,
    );
}

#[test]
fn ignored_status_result() {
    example(
        "ignored-status-result",
        r#"
import java.io.File;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.Lock;

class Files {
  void clean(File dir, Lock lock, java.util.concurrent.CountDownLatch latch) throws Exception {
    dir.delete(); // want "`delete` reports failure through its result"
    new File("x").mkdirs(); // want "`mkdirs` reports failure"
    lock.tryLock(); // want "`tryLock` reports failure"
    latch.await(1, TimeUnit.SECONDS); // want "`await` reports failure"
    boolean ok = dir.delete();
    latch.await();
  }
}
"#,
    );
}

#[test]
fn iterator_next_without_end() {
    example(
        "iterator-next-without-end",
        r#"
import java.util.Iterator;
import java.util.NoSuchElementException;

class Items implements Iterator<String> {
  private final String[] items = new String[0];
  private int index;

  public boolean hasNext() {
    return index < items.length;
  }

  public String next() { // want "never throws `NoSuchElementException`"
    return items[index++];
  }
}

class Checked implements Iterator<String> {
  private int index;

  public boolean hasNext() {
    return index < 3;
  }

  public String next() {
    if (index >= 3) {
      throw new NoSuchElementException();
    }
    index++;
    return "";
  }
}
"#,
    );
}

#[test]
fn servlet_instance_field() {
    example(
        "shared-servlet-state",
        r#"
import javax.servlet.http.HttpServlet;

class Counter extends HttpServlet {
  private int hits; // want "`hits` is shared by all requests"
  private final String name = "counter";
  private static int total;
}
"#,
    );
}

#[test]
fn wait_holding_two_locks() {
    example(
        "wait-holding-two-locks",
        r#"
class Queue {
  private final Object a = new Object();
  private final Object b = new Object();

  void take() throws InterruptedException {
    synchronized (a) {
      synchronized (b) {
        b.wait(); // want "the other stays locked"
      }
    }
    synchronized (a) {
      a.wait();
    }
  }

  synchronized void poll() throws InterruptedException {
    synchronized (b) {
      b.wait(); // want "the other stays locked"
    }
  }
}
"#,
    );
}

#[test]
fn unsynchronized_getter() {
    example(
        "unsynchronized-getter",
        r#"
class Account {
  private long balance;
  private String owner;

  synchronized void setBalance(long balance) {
    this.balance = balance;
  }

  long getBalance() { // want "`setBalance` is synchronized but this getter is not"
    return balance;
  }

  synchronized void setOwner(String owner) {
    this.owner = owner;
  }

  synchronized String getOwner() {
    return owner;
  }
}
"#,
    );
}

#[test]
fn value_based_identity() {
    example(
        "value-based-identity",
        r#"
import java.time.LocalDate;
import java.util.Optional;

class Dates {
  boolean same(LocalDate a, LocalDate b, Optional<String> x, Optional<String> y, Object o) {
    boolean p = a == b; // want "compares `LocalDate` values by identity"
    boolean q = x != y; // want "compares `Optional` values by identity"
    boolean r = a == null;
    boolean s = a.equals(b);
    boolean t = o == o;
    return p || q || r || s || t;
  }
}
"#,
    );
}

#[test]
fn serializable_inner_class() {
    example(
        "serializable-inner-class",
        r#"
import java.io.Serializable;

class Outer {
  class Inner implements Serializable {} // want "serializing this inner class fails"

  static class Nested implements Serializable {}
}

class Holder implements Serializable {
  class Part implements Serializable {} // want "drags its outer object"
}
"#,
    );
}

#[test]
fn compare_to_overload() {
    example(
        "compare-to-wrong-type",
        r#"
class Version implements Comparable<Version> {
  public int compareTo(Version other) {
    return 0;
  }

  public int compareTo(String other) { // want "does not take `Version`"
    return 0;
  }
}
"#,
    );
}

#[test]
fn finalizers_on_exit() {
    example(
        "finalizers-on-exit",
        r#"
class Shutdown {
  void run() {
    System.runFinalizersOnExit(true); // want "was removed in Java 11"
    System.exit(0);
  }
}
"#,
    );
}

#[test]
fn finalize_overload() {
    example(
        "finalize-overload",
        r#"
class Resource {
  protected void finalize(int code) {} // want "does not override `Object.finalize()`"

  int finalize(String reason) { // want "does not override"
    return 0;
  }

  @Override
  protected void finalize() {}
}
"#,
    );
}

#[test]
fn scheduled_pool_max_size() {
    example(
        "scheduled-pool-max-size",
        r#"
import java.util.concurrent.ScheduledThreadPoolExecutor;
import java.util.concurrent.ThreadPoolExecutor;

class Pools {
  void size(ScheduledThreadPoolExecutor scheduled, ThreadPoolExecutor plain) {
    scheduled.setMaximumPoolSize(10); // want "never grows past its core size"
    plain.setMaximumPoolSize(10);
  }
}
"#,
    );
}

#[test]
fn fresh_get_instance() {
    example(
        "fresh-get-instance",
        r#"
class Config {
  private static final Config INSTANCE = new Config();

  static Config getInstance() {
    return new Config(); // want "creates a new object on every call"
  }
}

class Registry {
  private static final Registry INSTANCE = new Registry();

  static Registry getInstance() {
    return INSTANCE;
  }
}
"#,
    );
}

#[test]
fn null_into_non_null() {
    example(
        "null-into-non-null",
        r#"
import javax.annotation.Nonnull;

class Holder {
  @Nonnull
  private String name = null; // want "initializes a variable annotated as never null"

  @Nonnull
  private String code = "";

  void reset() {
    code = null; // want "is assigned to a variable annotated as never null"
  }

  @Nonnull
  String find() {
    return null; // want "is returned from a method annotated"
  }

  String other() {
    return null;
  }
}
"#,
    );
}

#[test]
fn competing_test_annotations() {
    example(
        "competing-test-annotations",
        r#"
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class MathTest {
  @Test // want "make this method run twice"
  @ParameterizedTest
  @ValueSource(ints = {1, 2})
  void check(int value) {}

  @Test
  void plain() {}
}
"#,
    );
}

#[test]
fn skipped_junit_test() {
    example(
        "skipped-junit-test",
        r#"
import org.junit.jupiter.api.Test;

class SkippedTest {
  @Test // want "since it is private"
  private void hidden() {}

  @Test // want "since it is static"
  static void shared() {}

  @Test // want "since it is not `void`"
  int value() {
    return 1;
  }

  @Test
  void runs() {}
}
"#,
    );
}

#[test]
fn duplicate_lifecycle_method() {
    example(
        "duplicate-lifecycle-method",
        r#"
import org.junit.jupiter.api.BeforeEach;

class SetupTest {
  @BeforeEach
  void first() {}

  @BeforeEach // want "a second `@BeforeEach` method"
  void second() {}
}
"#,
    );
}

#[test]
fn nested_test_class_unmarked() {
    example(
        "nested-test-class-unmarked",
        r#"
import org.junit.jupiter.api.Nested;
import org.junit.jupiter.api.Test;

class OuterTest {
  class WhenEmpty { // want "never run without `@Nested`"
    @Test
    void isEmpty() {}
  }

  @Nested
  class WhenFull {
    @Test
    void isFull() {}
  }

  static class Helper {
    @Test
    void helps() {}
  }
}
"#,
    );
}

#[test]
fn spring_app_default_package() {
    example(
        "spring-app-default-package",
        r#"
import org.springframework.boot.autoconfigure.SpringBootApplication;

@SpringBootApplication // want "scans every class on the class path"
class Application {}
"#,
    );
}

#[test]
fn double_brace_initialization() {
    example(
        "anonymous-collection-subclass",
        r#"
import java.util.HashMap;
import java.util.Map;

class Defaults {
  Map<String, Integer> make() {
    Map<String, Integer> a = new HashMap<>() { // want "anonymous subclass of the collection"
      {
        put("a", 1);
      }
    };
    Map<String, Integer> b = new HashMap<>();
    b.put("a", 1);
    return a.isEmpty() ? b : a;
  }
}
"#,
    );
}

#[test]
fn int_product_widened() {
    example(
        "int-product-widened",
        r#"
class Sizes {
  long total(int count, int size, long big) {
    long a = count * size; // want "`count * size` is computed in `int`"
    long b = (long) count * size;
    long c = 60 * 60;
    long d = big * size;
    a = count * 1024; // want "computed in `int`"
    return a + b + c + d;
  }
}
"#,
    );
}

#[test]
fn thread_as_runnable() {
    example(
        "thread-as-runnable",
        r#"
import java.util.concurrent.ExecutorService;

class Workers {
  void start(ExecutorService executor, Runnable task) {
    Thread worker = new Thread(task);
    Thread wrapper = new Thread(worker); // want "a `Thread` is passed as a task"
    executor.submit(worker); // want "a `Thread` is passed as a task"
    executor.submit(task);
  }
}
"#,
    );
}

#[test]
fn index_of_positive() {
    example(
        "index-of-positive",
        r#"
class Parse {
  boolean check(String name) {
    boolean a = name.indexOf(':') > 0; // want "misses a match at index 0"
    boolean b = name.indexOf(':') >= 0;
    boolean c = 0 < name.indexOf("x"); // want "misses a match"
    return a || b || c;
  }
}
"#,
    );
}

#[test]
fn many_autowired_constructors() {
    example(
        "ambiguous-injection-constructors",
        r#"
import org.springframework.beans.factory.annotation.Autowired;

class Service {
  @Autowired
  Service(String a) {}

  @Autowired // want "already `@Autowired`"
  Service(String a, String b) {}

  @Autowired(required = false)
  Service(int c) {}
}
"#,
    );
}
