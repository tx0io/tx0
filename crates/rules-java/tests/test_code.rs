//! The rules on test code: `JUnit`, `AssertJ`, Mockito and `TestNG` used in ways that check less
//! than they seem to.

mod common;
mod fixes;

use common::{example, example_where_comments_matter};
use tx0_diagnostics::Applicability::Unsafe;

#[test]
fn assertion_caught_as_error() {
    example(
        "assertion-caught-as-error",
        r#"
class Checks {
  void run(int a) {
    try {
      assertEquals(1, a); // want "caught by the handler"
    } catch (AssertionError e) {
      log(e);
    }
    try {
      assertEquals(1, a);
    } catch (RuntimeException e) {
      log(e);
    }
  }
  void assertEquals(int a, int b) {}
  void log(Throwable t) {}
}
"#,
    );
}

#[test]
fn test_assertion_in_production() {
    example(
        "test-library-in-main-code",
        r#"
import static org.junit.Assert.assertTrue; // want "outside the tests"
import java.util.List;

class Service {
  void run(List<String> items) {
    assertTrue(!items.isEmpty());
  }
}
"#,
    );
}

#[test]
fn test_assertion_in_a_test_class_outside_the_test_directory() {
    // A JUnit class under src/main is still a test.
    example(
        "test-library-in-main-code",
        r#"
import static org.junit.Assert.assertTrue;
import org.junit.Test;

class Checks {
  @Test
  public void runs() {
    assertTrue(true);
  }
}
"#,
    );
}

#[test]
fn try_fail_catch() {
    example(
        "try-fail-catch",
        r#"
class ParserTest {
  void rejects() {
    try { // want "assertion of the thrown exception"
      parse("");
      fail();
    } catch (IllegalArgumentException e) {
    }
  }
  void parse(String s) {}
  void fail() {}
}
"#,
    );
}

#[test]
fn swapped_expected_actual() {
    example(
        "swapped-expected-actual",
        r#"
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.assertj.core.api.Assertions.assertThat;

class OrderTest {
  void run(int size, String name) {
    assertEquals(size, 3); // want "expected value stands where"
    assertEquals(3, size);
    assertEquals("message", size, 3); // want "expected value stands where"
    assertThat("bob").isEqualTo(name); // want "expected value stands where"
    assertThat(name).isEqualTo("bob");
  }
}
"#,
    );
}

#[test]
fn assertion_in_thread() {
    example(
        "assertion-in-thread",
        r#"
import java.util.concurrent.Executor;
import org.junit.jupiter.api.Test;

class ThreadTest {
  void run(Executor pool, int a) {
    new Thread(() -> assertEquals(1, a)).start(); // want "ends another thread"
    pool.execute(() -> {
      assertEquals(2, a); // want "ends another thread"
    });
    Runnable r = () -> assertEquals(3, a);
  }
  void assertEquals(int a, int b) {}
}
"#,
    );
}

#[test]
fn test_class_without_tests() {
    example(
        "test-class-without-tests",
        r#"
import org.junit.jupiter.api.Test;

class ParserTest { // want "declares no test"
  void helper() {}
}
class LexerTest {
  @Test
  void reads() {}
}
"#,
    );
}

#[test]
fn setup_without_super() {
    example(
        "setup-without-super",
        r#"
import junit.framework.TestCase;

class OldTest extends TestCase {
  protected void setUp() { // want "superclass's method is not called"
    init();
  }
  protected void tearDown() throws Exception {
    super.tearDown();
  }
  void init() {}
}
"#,
    );
}

#[test]
fn disabled_test_without_reason() {
    example(
        "disabled-test-without-reason",
        r#"
class SkipTest {
  @Disabled // want "without a reason"
  void a() {}
  @Disabled("flaky on Windows, see the issue tracker")
  void b() {}
}
"#,
    );
}

#[test]
fn assertion_without_message() {
    example(
        "bare-junit-assertion",
        r#"
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

class MessageTest {
  void run(boolean valid, int size) {
    assertTrue(valid); // want "has no message"
    assertTrue(valid, "the header is valid");
    assertEquals(3, size); // want "has no message"
  }
}
"#,
    );
}

#[test]
fn test_without_assertion() {
    example(
        "test-checks-nothing",
        r#"
import org.junit.jupiter.api.Test;

class EmptyTest {
  @Test
  void runs() { // want "checks nothing"
    new StringBuilder().append("x");
  }
  @Test
  void checks() {
    assertTrue(true);
  }
  @Test
  void helps() {
    check(1);
  }
  @Test(expected = IllegalStateException.class)
  void throwsIt() {
    new StringBuilder();
  }
  void assertTrue(boolean b) {}
  void check(int x) {}
}
"#,
    );
}

#[test]
fn unused_test_rule() {
    example(
        "unused-test-rule",
        r#"
import org.junit.Rule;
import org.junit.rules.TemporaryFolder;
import org.junit.rules.TestName;

class RuleTest {
  @Rule
  public TemporaryFolder folder = new TemporaryFolder(); // want "never used"
  @Rule
  public TestName name = new TestName();
  void run() {
    System.out.println(name.getMethodName());
  }
}
"#,
    );
}

#[test]
fn sleep_in_test() {
    example(
        "fixed-wait-in-test",
        r#"
import java.util.concurrent.TimeUnit;

class WaitTest {
  @Test
  void waits() throws Exception {
    Thread.sleep(100); // want "waits a fixed time"
    TimeUnit.SECONDS.sleep(1); // want "waits a fixed time"
  }
  void helper() throws Exception {
    Thread.sleep(100);
  }
}
"#,
    );
}

#[test]
fn expected_exception_mixed() {
    example(
        "expected-exception-mixed",
        r#"
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.ExpectedException;

class RuleTest {
  @Rule
  public ExpectedException thrown = ExpectedException.none();
  @Test
  public void fails() {
    thrown.expect(IllegalStateException.class);
    run();
    assertEquals(1, 2); // want "never runs"
  }
  void run() {}
  void assertEquals(int a, int b) {}
}
"#,
    );
}

#[test]
fn expected_exception_attribute() {
    example(
        "expected-exception-attribute",
        r#"
class OldTest {
  @Test(expected = IllegalStateException.class) // want "any line of this test"
  public void fails() {}
  @Test
  public void passes() {}
}
"#,
    );
}

#[test]
fn several_calls_in_throws_check() {
    example(
        "several-calls-in-throws-check",
        r#"
class ThrowsTest {
  void run(Parser parser) {
    assertThrows(IllegalStateException.class, () -> { // want "several calls here"
      parser.reset();
      parser.parse("");
    });
    assertThrows(IllegalStateException.class, () -> parser.parse(read())); // want "several calls here"
    assertThrows(IllegalStateException.class, () -> parser.parse(""));
  }
  String read() { return ""; }
  void assertThrows(Class<?> type, Runnable code) {}
  interface Parser {
    void reset();
    void parse(String s);
  }
}
"#,
    );
}

#[test]
fn generic_assertion_for_specific() {
    example(
        "generic-assertion-for-specific",
        r#"
class SpecificTest {
  void run(Object a, Object b) {
    assertTrue(a.equals(b)); // want "would show both values"
    assertTrue(a == null); // want "`assertNull`"
    assertFalse(a == b); // want "`assertSame`"
    assertTrue(a != null && b != null);
  }
  void assertTrue(boolean c) {}
  void assertFalse(boolean c) {}
}
"#,
    );
}

#[test]
fn public_jupiter_test() {
    let text = r#"
import org.junit.jupiter.api.Test;

class VisibleTest {
  @Test
  public void runs() { // want "does not need test methods to be public"
  }
  @Test
  void hidden() {
  }
}
"#;
    example("public-jupiter-test", text);
    let (out, applicabilities) = fixes::fixed("public-jupiter-test", text);
    assert!(out.contains("  @Test\n  void runs()"), "{out}");
    assert_eq!(applicabilities, vec![Unsafe]);
}

#[test]
fn junit4_test_import() {
    example(
        "junit4-test-import",
        r#"
import org.junit.Test; // want "annotation of JUnit 4"
import org.junit.Assert;

class OldTest {
  @Test
  public void runs() {
    Assert.assertTrue(true);
  }
}
"#,
    );
}

#[test]
fn unannotated_setup() {
    example(
        "unannotated-setup",
        r#"
import org.junit.jupiter.api.Test;

class SetupTest {
  Object value;
  void setUp() { // want "JUnit never calls"
    value = new Object();
  }
  @Test
  void runs() {}
}
"#,
    );
}

#[test]
fn description_after_assertion() {
    example(
        "description-after-assertion",
        r#"
import static org.assertj.core.api.Assertions.assertThat;

class DescribeTest {
  void run(int size) {
    assertThat(size).isEqualTo(3).as("the size"); // want "never shown"
    assertThat(size).as("the size").isEqualTo(3);
  }
}
"#,
    );
}

#[test]
fn assertj_dedicated_assertion() {
    example(
        "assertj-dedicated-assertion",
        r#"
import static org.assertj.core.api.Assertions.assertThat;
import java.util.List;

class DedicatedTest {
  void run(List<String> items, String name) {
    assertThat(items.size()).isEqualTo(3); // want "dedicated assertion"
    assertThat(items.isEmpty()).isTrue(); // want "dedicated assertion"
    assertThat(name.contains("a")).isFalse(); // want "dedicated assertion"
    assertThat(items).hasSize(3);
  }
}
"#,
    );
}

#[test]
fn vacuous_element_assertion() {
    example(
        "vacuous-element-assertion",
        r#"
import static org.assertj.core.api.Assertions.assertThat;
import java.util.List;

class AllTest {
  void run(List<String> items) {
    assertThat(items).allMatch(s -> !s.isEmpty()); // want "passes on an empty collection"
    assertThat(items).isNotEmpty().allMatch(s -> !s.isEmpty());
  }
}
"#,
    );
}

#[test]
fn split_assertion_chain() {
    example(
        "split-assertion-chain",
        r#"
import static org.assertj.core.api.Assertions.assertThat;

class ChainTest {
  void run(String name, String other) {
    assertThat(name).startsWith("a");
    assertThat(name).endsWith("z"); // want "one chain would do"
    assertThat(other).isNotNull();
  }
}
"#,
    );
}

#[test]
fn bare_thrown_by() {
    example(
        "bare-thrown-by",
        r#"
import static org.assertj.core.api.Assertions.assertThatThrownBy;

class ThrownTest {
  void run() {
    assertThatThrownBy(() -> parse("")); // want "any exception satisfies"
    assertThatThrownBy(() -> parse("")).isInstanceOf(IllegalStateException.class);
  }
  void parse(String s) {}
}
"#,
    );
}

#[test]
fn many_assertions_in_test() {
    let mut body = String::new();
    for _ in 0..26 {
        body.push_str("    assertTrue(true);\n");
    }
    let text = format!(
        "class ManyTest {{\n  @Test\n  void many() {{ // want \"more than 25 assertions\"\n{body}  }}\n  void assertTrue(boolean b) {{}}\n}}\n"
    );
    example("many-assertions-in-test", &text);
}

#[test]
fn repeated_test_shape() {
    example(
        "repeated-test-shape",
        r#"
class ShapeTest {
  @Test
  void one() {
    assertEquals(1, parse("1"));
  }
  @Test
  void two() {
    assertEquals(2, parse("2"));
  }
  @Test
  void three() { // want "repeats the code of others"
    assertEquals(3, parse("3"));
  }
  int parse(String s) { return 0; }
  void assertEquals(int a, int b) {}
}
"#,
    );
}

#[test]
fn random_test_data() {
    example(
        "random-test-data",
        r#"
import java.util.Random;
import java.util.UUID;

class RandomTest {
  @Test
  void run() {
    int a = new Random().nextInt(); // want "hard to repeat"
    String b = UUID.randomUUID().toString(); // want "hard to repeat"
    int c = new Random(42).nextInt();
  }
}
"#,
    );
}

#[test]
fn uninitialized_mocks() {
    example(
        "uninitialized-mocks",
        r#"
import org.mockito.Mock;

class ServiceTest {
  @Mock
  Repository repository; // want "nothing initializes"
  interface Repository {}
}
"#,
    );
    example(
        "uninitialized-mocks",
        r"
import org.mockito.Mock;
import org.mockito.MockitoAnnotations;

class ServiceTest {
  @Mock
  Repository repository;
  void setUp() {
    MockitoAnnotations.openMocks(this);
  }
  interface Repository {}
}
",
    );
}

#[test]
fn redundant_eq_matchers() {
    example(
        "eq-wrapped-arguments",
        r#"
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

class StubTest {
  void run(Repo repo) {
    when(repo.find(eq(1), eq("a"))).thenReturn(null); // want "wrapped in `eq`"
    verify(repo).find(eq(1), eq("a")); // want "wrapped in `eq`"
    when(repo.find(eq(1), any())).thenReturn(null);
  }
  interface Repo {
    Object find(int id, String name);
  }
}
"#,
    );
}

#[test]
fn mixed_argument_matchers() {
    example(
        "mixed-argument-matchers",
        r#"
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.eq;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

class StubTest {
  void run(Repo repo, String name) {
    when(repo.find(1, any())).thenReturn(null); // want "Mockito rejects this"
    verify(repo).find(any(), name); // want "Mockito rejects this"
    when(repo.find(eq(1), any())).thenReturn(null);
    when(repo.find(1, name)).thenReturn(null);
  }
  interface Repo {
    Object find(int id, String name);
  }
}
"#,
    );
}

#[test]
fn consumer_without_assertion() {
    example(
        "consumer-without-assertion",
        r#"
import static org.assertj.core.api.Assertions.assertThat;
import java.util.List;

class ConsumerTest {
  void run(List<String> items) {
    assertThat(items).allSatisfy(s -> s.isEmpty()); // want "asserts nothing"
    assertThat(items).allSatisfy(s -> assertThat(s).isNotEmpty());
  }
}
"#,
    );
}

#[test]
fn assert_statement_in_test() {
    example(
        "assert-keyword-in-test",
        r#"
class AssertTest {
  @Test
  void run() {
    int a = 1;
    assert a == 1; // want "only with assertions enabled"
  }
}
"#,
    );
}

#[test]
fn duplicate_data_provider() {
    example(
        "duplicate-data-provider",
        r#"
class ProviderTest {
  @DataProvider(name = "sizes")
  Object[][] a() { return new Object[0][]; }
  @DataProvider(name = "sizes")
  Object[][] b() { return new Object[0][]; } // want "same name"
  @DataProvider
  Object[][] c() { return new Object[0][]; }
}
"#,
    );
}

#[test]
fn invalid_data_provider_type() {
    example(
        "invalid-data-provider-type",
        r#"
import java.util.List;

class ProviderTest {
  @DataProvider
  List<Object[]> rows() { return null; } // want "cannot read rows"
  @DataProvider
  Object[][] good() { return new Object[0][]; }
}
"#,
    );
}

#[test]
fn javadoc_test_tag() {
    example_where_comments_matter(
        "javadoc-test-tag",
        r#"
class OldTest {
  /** @testng.test groups = "fast" */ // want "no longer reads"
  public void run() {}
}
"#,
    );
}

#[test]
fn mock_field_without_annotation() {
    example(
        "mock-field-without-annotation",
        r#"
import static org.mockito.Mockito.mock;

@ExtendWith(MockitoExtension.class)
class MockTest {
  Repo repo = mock(Repo.class); // want "`@Mock` would create"
  interface Repo {}
}
"#,
    );
}

#[test]
fn mock_inside_stubbing() {
    example(
        "mock-inside-stubbing",
        r#"
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.when;

class StubTest {
  void run(Repo repo) {
    when(repo.child()).thenReturn(mock(Repo.class)); // want "middle of stubbing"
  }
  interface Repo {
    Repo child();
  }
}
"#,
    );
}

#[test]
fn qualified_mockito_call() {
    example(
        "qualified-mockito-call",
        r#"
import org.mockito.Mockito;

class StubTest {
  void run() {
    Repo repo = Mockito.mock(Repo.class); // want "static import"
    Mockito.verify(repo).child(); // want "static import"
  }
  interface Repo {
    Repo child();
  }
}
"#,
    );
}

#[test]
fn clock_in_test() {
    example(
        "clock-in-test",
        r#"
import java.time.Instant;

class ClockTest {
  @Test
  void run() {
    long a = System.currentTimeMillis(); // want "reads the system clock"
    Instant b = Instant.now(); // want "reads the system clock"
  }
  long helper() {
    return System.currentTimeMillis();
  }
}
"#,
    );
}

#[test]
fn legacy_assertions_in_jupiter() {
    example(
        "legacy-assertions-in-jupiter",
        r#"
import org.junit.jupiter.api.Test;
import static org.junit.Assert.assertEquals; // want "assertions of JUnit 4"

class MixedTest {
  @Test
  void run() {
    assertEquals(1, 1);
  }
}
"#,
    );
}
