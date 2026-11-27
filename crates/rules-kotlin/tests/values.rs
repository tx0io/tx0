mod common;

use common::{example, fixed};
use tx0_diagnostics::Applicability;

#[test]
fn not_null_assertion() {
    example(
        "not-null-assertion",
        r#"
fun name(user: User?): String {
    val first = user!!.name // want "`user!!` throws `NullPointerException`"
    return first ?: requireNotNull(user).name
}
"#,
    );
}

#[test]
fn redundant_not_null_assertion() {
    example(
        "redundant-not-null-assertion",
        r#"
class Greeter(private val prefix: String, private val suffix: String?) {
    fun greet(name: String, other: String?): String {
        val local = "x"
        val a = name!! // want "`name` can never be null"
        val b = other!!
        val c = local!! // want "`local` can never be null"
        val d = suffix!!
        val e = prefix!! // want "`prefix` can never be null"
        val f = "text"!! // want "can never be null"
        return a + b + c + d + e + f
    }

    fun <T> generic(value: T): T = value!!
}
"#,
    );
    let (text, applicabilities) =
        fixed("redundant-not-null-assertion", "fun f(name: String) = name!!.length\n");
    assert_eq!(text, "fun f(name: String) = name.length\n");
    assert_eq!(applicabilities, [Applicability::Safe]);
}

#[test]
fn safe_call_then_not_null() {
    example(
        "safe-call-then-not-null",
        r#"
fun city(user: User?): String {
    val a = user?.address!! // want "`user?.address!!` throws when the safe call gives null"
    val b = user?.address()!! // want "`user?.address()!!` throws"
    val c = user!!.address
    return a + b + c
}
"#,
    );
}

#[test]
fn redundant_safe_call() {
    example(
        "redundant-safe-call",
        r#"
fun lengths(name: String, other: String?, items: List<String>): Int {
    val a = name?.length // want "`name` can never be null, so `?.` checks nothing"
    val b = other?.length
    val c = "text"?.length // want "can never be null"
    val d = items?.size // want "`items` can never be null"
    return (a ?: 0) + (b ?: 0) + (c ?: 0) + (d ?: 0)
}
"#,
    );
    let (text, _) = fixed("redundant-safe-call", "fun f(name: String) = name?.length\n");
    assert_eq!(text, "fun f(name: String) = name.length\n");
}

#[test]
fn elvis_returns_null() {
    example(
        "elvis-returns-null",
        r#"
fun pick(value: String?, fallback: String?): String? {
    val a = value ?: null // want "`value ?: null` is the same as `value`"
    val b = value ?: fallback
    return a ?: b
}
"#,
    );
    let (text, _) = fixed("elvis-returns-null", "fun f(v: String?) = v ?: null\n");
    assert_eq!(text, "fun f(v: String?) = v\n");
}

#[test]
fn null_check_returns_same() {
    example(
        "null-check-returns-same",
        r#"
fun same(value: String?): String? {
    val a = if (value != null) value else null // want "the null check gives `value` either way"
    val b = if (value == null) null else value // want "the null check gives `value` either way"
    val c = if (value != null) value.trim() else null
    return a ?: b ?: c
}
"#,
    );
}

#[test]
fn equals_null_call() {
    example(
        "equals-null-call",
        r#"
fun check(value: Any) {
    if (value.equals(null)) println("never") // want "`equals(null)` is always false"
    if (value.equals("x")) println("maybe")
}
"#,
    );
}

#[test]
fn nan_comparison() {
    example(
        "compared-with-nan",
        r#"
fun check(x: Double, y: Float) {
    if (x == Double.NaN) println("never") // want "comparing with `Double.NaN` is always false"
    if (Float.NaN != y) println("always") // want "comparing with `Float.NaN` is always true"
    if (x.isNaN()) println("ok")
}
"#,
    );
}

#[test]
fn float_literal_equality() {
    example(
        "float-literal-equality",
        r#"
fun check(total: Double, ratio: Float) {
    if (total == 0.1) println("rarely") // want "`0.1` is not exactly representable"
    if (ratio != 0.3f) println("often") // want "`0.3f` is not exactly representable"
    if (total == 0.5) println("exact")
    if (total == 0.0) println("zero")
    if (total == 2.0) println("whole")
}
"#,
    );
}

#[test]
fn identity_comparison_with_literal() {
    example(
        "identity-comparison-with-literal",
        r#"
fun check(name: String, count: Int?, other: Any?) {
    if (name === "admin") println("maybe") // want "`===` compares identity with the literal"
    if (count !== 1000) println("maybe") // want "`!==` compares identity with the literal `1000`"
    if (other === null) println("fine")
    if (name == "admin") println("fine")
}
"#,
    );
}

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"
class Box(var width: Int) {
    var height = 0
    var depth = 0
        set(value) {
            field = value
            redraw()
        }

    fun resize(width: Int, view: View) {
        var local = width
        local = local // want "`local` is assigned to itself"
        this.height = this.height // want "`this.height` is assigned to itself"
        height = height // want "`height` is assigned to itself"
        this.width = width
        depth = depth
        view.layoutParams = view.layoutParams
    }
}
"#,
    );
}

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"
fun compare(a: Int, b: Boolean, x: Double, items: List<Int>) {
    if (a == a) println("always") // want "both operands of `==` are `a`"
    if (b && b) println("redundant") // want "both operands of `&&` are `b`"
    if (a < a) println("never") // want "both operands of `<` are `a`"
    val zero = a - a // want "both operands of `-` are `a`"
    if (x != x) println("NaN")
    if (items.size == items.size) println("calls are left alone")
    if (1 == 1) println("constants")
    val sum = a + a
}
"#,
    );
}

#[test]
fn abs_can_be_negative() {
    example(
        "abs-can-be-negative",
        r#"
import kotlin.math.abs
import kotlin.random.Random

fun bucket(key: Any, buckets: Int, random: java.util.Random): Int {
    val a = abs(key.hashCode()) % buckets // want "`abs(key.hashCode())` is negative"
    val b = Math.abs(random.nextInt()) % buckets // want "`abs(random.nextInt())` is negative"
    val c = key.hashCode().absoluteValue % buckets // want "`key.hashCode().absoluteValue` is negative"
    val d = abs(random.nextInt(10))
    val e = Random.nextInt().mod(buckets)
    return a + b + c + d + e
}
"#,
    );
}

#[test]
fn odd_check_with_remainder() {
    example(
        "odd-check-with-remainder",
        r#"
fun parity(n: Int): Boolean {
    if (n % 2 == 1) return true // want "the remainder of a negative odd number is -1"
    if (1 != n % 2) return false // want "the remainder of a negative odd number is -1"
    return n % 2 != 0
}
"#,
    );
}

#[test]
fn bigdecimal_from_double() {
    example(
        "decimal-from-binary-fraction",
        r#"
import java.math.BigDecimal

val price = BigDecimal(0.1) // want "`BigDecimal(0.1)` holds the binary approximation"
val exact = BigDecimal("0.1")
val whole = BigDecimal(10)
"#,
    );
    let (text, _) = fixed("decimal-from-binary-fraction", "val p = BigDecimal(0.25)\n");
    assert_eq!(text, "val p = BigDecimal(\"0.25\")\n");
}

#[test]
fn format_argument_count() {
    example(
        "format-argument-count",
        r#"
fun messages(name: String, count: Int, args: Array<Any>) {
    val a = String.format("%s has %d items", name) // want "the format asks for 2 arguments but 1 are passed"
    val b = "%s: %d%%".format(name, count, 3) // want "the format uses 2 arguments but 3 are passed"
    val g = "%s".format(java.util.Locale.ROOT, name)
    val c = "%s and %s%n".format(name, name)
    val d = String.format(java.util.Locale.ROOT, "%.2f", 1.5)
    val e = "%1\$s %1\$s".format(name)
    val f = "%s %s".format(*args)
}
"#,
    );
}
