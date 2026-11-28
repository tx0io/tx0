mod common;

use common::example;

#[test]
fn assertion_arguments_swapped() {
    example(
        "assertion-arguments-swapped",
        r#"
class ParserTest {
    @Test
    fun parses() {
        assertEquals(parse("1"), 1) // want "the literal expected value is passed as the actual one"
        assertEquals(1, parse("1"))
        assertEquals("the sum", sum(), 3) // want "the literal expected value is passed"
        assertEquals(expected = 1, actual = parse("1"))
        assertEquals(a, b)
    }
}
"#,
    );
}

#[test]
fn assert_equals_with_boolean() {
    example(
        "assert-equals-with-boolean",
        r#"
fun check() {
    assertEquals(true, isReady()) // want "`assertTrue` says this directly"
    assertEquals(false, isDone()) // want "`assertFalse` says this directly"
    assertEquals(1, count())
}
"#,
    );
}

#[test]
fn assertion_compares_value_with_itself() {
    example(
        "assert-on-same-expression",
        r#"
fun check(result: Int, user: User) {
    assertEquals(result, result) // want "`result` is compared with itself"
    assertSame(user.name, user.name) // want "`user.name` is compared with itself"
    assertEquals(next(), next())
    assertEquals(3, result)
}
"#,
    );
}

#[test]
fn assert_true_with_comparison() {
    example(
        "assert-true-with-comparison",
        r#"
fun check(a: Int, b: Int) {
    assertTrue(a == b) // want "`assertEquals` would show both values when this fails"
    assertFalse(a == 3) // want "`assertNotEquals` would show both values"
    assertTrue(a > b)
}
"#,
    );
}

#[test]
fn disabled_test_without_reason() {
    example(
        "disabled-test-without-reason",
        r#"
class FlakyTest {
    @Ignore // want "the test is disabled without a reason"
    @Test
    fun one() {}

    @Disabled("waits for the new parser")
    @Test
    fun two() {}
}
"#,
    );
}

#[test]
fn sleep_in_test() {
    example(
        "test-waits-with-sleep",
        r#"
class WorkerTest {
    @Test
    fun finishes() {
        start()
        Thread.sleep(500) // want "the test sleeps for a fixed time"
        assertTrue(done())
    }

    fun helper() {
        Thread.sleep(10)
    }
}
"#,
    );
}
