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
    assert_eq!(applicabilities, [Applicability::Unsafe]);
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
    let (text, applicabilities) = fixed("decimal-from-binary-fraction", "val p = BigDecimal(0.25)\n");
    assert_eq!(text, "val p = BigDecimal(\"0.25\")\n");
    assert_eq!(applicabilities, [Applicability::Safe]);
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

#[test]
fn compare_to_exact_value() {
    example(
        "compare-to-exact-value",
        r#"
fun order(a: String, b: String): Boolean {
    if (a.compareTo(b) == 1) return true // want "`compareTo` may return any positive number, not only 1"
    if (-1 == a.compareTo(b)) return false // want "any negative number"
    return a.compareTo(b) == 0 || a.compareTo(b) > 0
}
"#,
    );
}

#[test]
fn division_by_literal_zero() {
    example(
        "division-by-literal-zero",
        r#"
fun ratio(a: Int, b: Double): Double {
    val x = a / 0 // want "dividing by the integer `0`"
    var y = a
    y %= 0 // want "dividing by the integer `0`"
    return b / 0.0 + x / 1 + y
}
"#,
    );
}

#[test]
fn comparison_result_unused() {
    example(
        "comparison-result-unused",
        r#"
fun update(a: Int, b: Int, items: List<Int>): Boolean {
    var total = a
    total == b // want "the result of `total == b` is not used"
    a is Int // want "the result of `a is Int` is not used"
    if (a > 1) {
        a < b // want "the result of `a < b` is not used"
    }
    val ok = items.any { it == a }
    return total == b
}
"#,
    );
}

#[test]
fn unary_operator_on_own_line() {
    example(
        "unary-operator-on-own-line",
        r#"
fun price(base: Int, discount: Int): Int {
    val total = base
        - discount // want "the value of `- discount` is dropped"
    val negative = -discount
    val ok = !true
    return total + negative
}
"#,
    );
}

#[test]
fn negated_is_or_in() {
    example(
        "negated-is-or-in",
        r#"
fun check(x: Any, items: List<Any>): Boolean {
    if (!(x is String)) return false // want "`!is` says this without the negation"
    return !(x in items) // want "`!in` says this without the negation"
}
"#,
    );
    let (text, applicability) = fixed("negated-is-or-in", "val a = !(x is String) && !(y in z)\n");
    assert_eq!(text, "val a = x !is String && y !in z\n");
    assert_eq!(applicability, vec![Applicability::Unsafe, Applicability::Unsafe]);
}

#[test]
fn literal_cast_to_other_type() {
    example(
        "literal-cast-to-other-type",
        r#"
fun values(x: Any) {
    val n = "42" as Int // want "`as Int` always throws `ClassCastException` on this literal"
    val s = 42 as String // want "`as String` always throws"
    val t = "42" as String
    val u = x as Int
    val v = "42" as? Int
}
"#,
    );
}

#[test]
fn char_literal_to_number() {
    example(
        "char-literal-to-number",
        r#"
fun digits(c: Char): Int {
    val seven = '7'.toInt() // want "`toInt()` gives the code of `'7'`, not a digit"
    val big = 'a'.toLong() // want "`toLong()` gives the code of `'a'`"
    return seven + c.code + "7".toInt()
}
"#,
    );
    let (text, _) = fixed("char-literal-to-number", "val a = 'x'.toInt() + 'y'.toLong()\n");
    assert_eq!(text, "val a = 'x'.code + 'y'.code.toLong()\n");
}

#[test]
fn sort_to_take_one() {
    example(
        "sort-to-take-one",
        r#"
fun extremes(items: List<Int>, people: List<String>) {
    val low = items.sorted().first() // want "`sorted()` sorts everything to take one element with `first()`"
    val longest = people.sortedBy { it.length }.lastOrNull() // want "`sortedBy()` sorts everything"
    val firstTwo = items.sorted().take(2)
    val small = items.minOrNull()
}
"#,
    );
}

#[test]
fn contains_on_map_view() {
    example(
        "contains-on-map-view",
        r#"
fun lookup(map: Map<String, Int>, key: String): Boolean {
    if (map.keys.contains(key)) return true // want "the map answers this directly with `containsKey`"
    if (3 in map.values) return true // want "the map answers this directly with `containsValue`"
    return map.containsKey(key) || key in map
}
"#,
    );
}

#[test]
fn map_then_flatten() {
    example(
        "map-then-flatten",
        r#"
fun words(lines: List<String>): List<String> {
    val all = lines.map { it.split(" ") }.flatten() // want "`map` and `flatten` build a list of lists"
    return all + lines.flatMap { it.split(" ") }
}
"#,
    );
}

#[test]
fn repeated_conversion() {
    example(
        "repeated-conversion",
        r#"
fun copies(items: Sequence<Int>): Set<Int> {
    val list = items.toList().toList() // want "`toList()` is applied to the result of `toList()`"
    return list.toSet()
}
"#,
    );
    let (text, _) = fixed("repeated-conversion", "val a = b.toSet().toSet()\n");
    assert_eq!(text, "val a = b.toSet()\n");
}

#[test]
fn elvis_to_empty() {
    example(
        "elvis-empty-default",
        r#"
fun show(name: String?, items: List<Int>?, a: String?, b: String) {
    val label = name ?: "" // want "`orEmpty()` says this by name"
    val list = items ?: emptyList() // want "`orEmpty()` says this by name"
    val other = name ?: "none"
    val joined = (a + b) ?: ""
}
"#,
    );
    let (text, _) = fixed("elvis-empty-default", "val a = user?.name ?: \"\"\n");
    assert_eq!(text, "val a = user?.name.orEmpty()\n");
}

#[test]
fn null_or_empty_by_hand() {
    example(
        "null-or-empty-by-hand",
        r#"
fun blank(name: String?, other: String?): Boolean {
    if (name == null || name.isEmpty()) return true // want "`isNullOrEmpty()` says this by name"
    if (other == null || other.isBlank()) return true // want "`isNullOrBlank()` says this by name"
    return name == null || other!!.isEmpty()
}
"#,
    );
    let (text, _) = fixed("null-or-empty-by-hand", "val a = s == null || s.isEmpty()\n");
    assert_eq!(text, "val a = s.isNullOrEmpty()\n");
}

#[test]
fn case_converted_for_comparison() {
    example(
        "case-converted-for-comparison",
        r#"
fun same(a: String, b: String): Boolean {
    if (a.lowercase() == b.lowercase()) return true // want "both sides are converted with `lowercase()`"
    if (a.lowercase() == b.uppercase()) return false
    return a.equals(b, ignoreCase = true)
}
"#,
    );
}

#[test]
fn decimal_equality_with_scale() {
    example(
        "decimal-equality-with-scale",
        r#"
import java.math.BigDecimal

fun free(amount: BigDecimal, price: BigDecimal): Boolean {
    if (amount == BigDecimal.ZERO) return true // want "`BigDecimal` equality also compares the scale"
    if (price.equals(BigDecimal("1.50"))) return true // want "`BigDecimal` equality also compares the scale"
    return amount.compareTo(BigDecimal.ZERO) == 0 || amount == price
}
"#,
    );
}

#[test]
fn arithmetic_identity() {
    example(
        "arithmetic-identity",
        r#"
fun scale(x: Int, y: Double): Double {
    val a = x * 1 // want "multiplying by 1 gives the same value"
    val b = y / 1 // want "dividing by 1 gives the same value"
    val c = x - 0 // want "subtracting 0 gives the same value"
    return a + b + c + y * 1.5 + x / 2 + 1 / x
}
"#,
    );
}

#[test]
fn integer_literal_division_truncates() {
    example(
        "integer-literal-division-truncates",
        r#"
fun half(x: Double): Double {
    val ratio = 1 / 2 // want "`1 / 2` is an integer division and gives 0"
    val exact = 10 / 2
    return x * ratio + 1.0 / 2 + exact
}
"#,
    );
}

#[test]
fn random_created_per_use() {
    example(
        "random-created-per-use",
        r#"
import java.util.Random

val shared = Random()

fun roll(): Int {
    val a = Random().nextInt(6) // want "a new `Random` is created for one `nextInt()`"
    val b = Random(42).nextInt(6)
    return a + b + shared.nextInt(6)
}
"#,
    );
}

#[test]
fn safe_cast_then_assert() {
    example(
        "safe-cast-then-assert",
        r#"
fun name(x: Any): String {
    val a = (x as? String)!! // want "a failed cast becomes a `NullPointerException`"
    return a + x as String
}
"#,
    );
}

#[test]
fn map_index_asserted() {
    example(
        "map-index-asserted",
        r#"
fun price(prices: Map<String, Int>, items: List<Int>): Int {
    val a = prices["apple"]!! // want "`getValue(key)` would name the missing key"
    return a + prices.getValue("pear") + items[0]
}
"#,
    );
}

#[test]
fn duplicate_key_in_literal_map() {
    example(
        "duplicate-key-in-literal-map",
        r#"
val codes = mapOf(
    "ok" to 200,
    "missing" to 404,
    "ok" to 201, // want "is listed twice"
)
val flags = setOf(1, 2, 1) // want "the element `1` is listed twice"
val fine = mapOf("a" to 1, "b" to 1)
"#,
    );
}

#[test]
fn negative_size_check() {
    example(
        "negative-size-check",
        r#"
fun check(items: List<String>, name: String, size: Int, box: Box) {
    if (items.size < 0) return // want "`items.size < 0` is always false"
    if (name.length >= 0) println(name) // want "is always true"
    if (0 > items.count()) return // want "is always false"
    if (listOf(1).size >= 0) println() // want "is always true"
    if (items.size <= 0) return
    if (size < 0) return
    if (box.size < 0) return
    if (items.size > 0) println(items)
}
"#,
    );
}

#[test]
fn self_bulk_operation() {
    example(
        "self-bulk-operation",
        r#"
fun merge(items: MutableList<Int>, other: MutableList<Int>, holder: Holder) {
    items.removeAll(items) // want "`items.removeAll(items)` passes the collection to its own `removeAll`, which empties it"
    holder.list.addAll(holder.list) // want "adds every element a second time"
    items.containsAll(items) // want "is always `true`"
    items.addAll(other)
    holder.next().addAll(holder.next())
    items.removeAll { it > 3 }
}
"#,
    );
}

#[test]
fn jdbc_index_zero() {
    example(
        "jdbc-index-zero",
        r#"
import java.sql.Connection
import java.sql.ResultSet

fun load(connection: Connection, rows: ResultSet, form: Form) {
    val statement = connection.prepareStatement("select name from users where id = ?")
    statement.setInt(0, 7) // want "`setInt` is given index 0, but JDBC counts from 1"
    statement.setInt(1, 7)
    val name = rows.getString(0) // want "`getString` is given index 0"
    connection.prepareStatement("select 1").use { it.setString(0, "x") } // want "index 0"
    statement.executeQuery().use { result -> result.getLong(0) } // want "index 0"
    form.setField(0, "x")
    rows.getString(1)
}
"#,
    );
}

#[test]
fn lateinit_never_assigned() {
    example(
        "lateinit-never-assigned",
        r#"
class Screen {
    private lateinit var adapter: Adapter // want "`adapter` is read but never assigned, so reading it throws"
    private lateinit var title: String
    private lateinit var unused: String
    private lateinit var checked: String
    @Inject private lateinit var injected: Service
    lateinit var open: String

    fun setUp(other: Screen) {
        title = "x"
        this.checked = "y"
    }

    fun show() {
        adapter.notify()
        println(title + injected + open + checked)
        if (::checked.isInitialized) println(checked)
    }
}
"#,
    );
}

#[test]
fn lateinit_compared_with_null() {
    example(
        "lateinit-compared-with-null",
        r#"
class Screen {
    lateinit var adapter: Adapter
    var label: String? = null

    fun show(other: Screen) {
        if (adapter == null) return // want "`adapter` is `lateinit` and never `null`"
        if (null != this.adapter) println() // want "`adapter` is `lateinit`"
        if (label == null) return
        if (other.adapter == null) return
        if (::adapter.isInitialized) println(adapter)
    }

    fun local() {
        val adapter: Adapter? = find()
        if (adapter == null) return
    }
}
"#,
    );
}

#[test]
fn reversed_compound_assignment() {
    example(
        "reversed-compound-assignment",
        r#"
fun total(prices: List<Int>): Int {
    var sum = 0
    var count = 10
    for (price in prices) {
        sum =+ price // want "`=+` assigns `+price`; `+=` was probably meant"
        count =- 1 // want "`=-` assigns `-1`"
    }
    sum = -count
    count = +sum
    sum=-1
    sum += 2
    return sum + count
}
"#,
    );
}
