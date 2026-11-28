mod common;

use common::{example, example_where_comments_matter, fixed};

#[test]
fn unused_variable() {
    example(
        "unused-variable",
        r#"
fun compute(items: List<Int>): Int {
    val total = items.sum()
    val unused = items.size // want "`unused` is never read"
    var written = 0 // want "`written` is never read"
    written = 3
    val (first, second) = items.first() to items.last() // want "`second` is never read"
    val _ignored = 1
    items.forEach { val inner = it } // want "`inner` is never read"
    return total + first
}
"#,
    );
}

#[test]
fn unused_private_member() {
    example(
        "private-member-never-used",
        r#"
class Service {
    private val used = 1
    private val unused = 2 // want "the private property `unused` is never used"
    private fun helper() = used // want "the private function `helper` is never used"
    private fun referenced() = 3
    @Inject
    private lateinit var injected: Any
    private val serialVersionUID = 1L

    fun run() = listOf(1).map { it + referenced() }
}

private fun topLevel() = 1 // want "the private function `topLevel` is never used"
private fun byReference() = 2
val reference = ::byReference
"#,
    );
}

#[test]
fn unused_import() {
    example(
        "unused-import",
        r#"
import java.io.File
import java.util.Date // want "`java.util.Date` is imported and not used"
import kotlin.properties.Delegates.getValue
import java.util.concurrent.*
import kotlin.math.max as maximum
import kotlin.math.min as minimum // want "`kotlin.math.min` is imported and not used"
import java.time.Instant

/** Uses [Instant] in documentation. */
fun read(path: String) = File(path).readText().length + maximum(1, 2)
"#,
    );
    let (text, _) = fixed("unused-import", "import a.B\nimport a.C\n\nval x = B()\n");
    assert_eq!(text, "import a.B\n\nval x = B()\n");
}

#[test]
fn var_could_be_val() {
    example(
        "var-could-be-val",
        r#"
fun build(): String {
    var prefix = "a" // want "`prefix` is never assigned again and can be a `val`"
    var count = 0
    count++
    var label = "x"
    listOf(1).forEach { label = "y" }
    var later: String
    later = "z"
    return prefix + count + label + later
}
"#,
    );
    let (text, _) = fixed("var-could-be-val", "fun f(): Int {\n    var x = 1\n    return x\n}\n");
    assert_eq!(text, "fun f(): Int {\n    val x = 1\n    return x\n}\n");
}

#[test]
fn unused_parameter() {
    example(
        "unused-parameter",
        r#"
class Formatter {
    private fun format(value: Int, width: Int): String = value.toString() // want "the parameter `width` is never read"
    fun public(value: Int, unusedHere: Int) = value
    private fun ignored(_unusedFlag: Boolean, unusedSize: Int) = 1
    override fun toString() = format(1, 2) + ignored(true, 1)
}
"#,
    );
}

#[test]
fn redundant_unit_return_type() {
    example(
        "redundant-unit-return-type",
        r#"
fun log(message: String): Unit { // want "`Unit` is the return type already"
    println(message)
}

fun done(): Unit = println("done")
"#,
    );
    let (text, _) = fixed("redundant-unit-return-type", "fun f(): Unit {\n}\n");
    assert_eq!(text, "fun f() {\n}\n");
}

#[test]
fn empty_primary_constructor() {
    example(
        "empty-primary-constructor",
        r#"
class Cache() // want "the empty primary constructor can be left out"
class Inject @Inject constructor()
class Both() {
    constructor(size: Int) : this()
}
"#,
    );
    let (text, _) = fixed("empty-primary-constructor", "class A() {\n}\n");
    assert_eq!(text, "class A {\n}\n");
}

#[test]
fn redundant_semicolon() {
    example(
        "redundant-semicolon",
        r#"
fun count(): Int {
    val a = 1; // want "the `;` is not needed"
    val b = 2; val c = 3
    return a + b + c
}

enum class Color {
    RED, GREEN;

    fun dark() = this == RED
}
"#,
    );
}

#[test]
fn locale_dependent_case_conversion() {
    example(
        "locale-dependent-case-conversion",
        r#"
fun keys(name: String): String {
    val a = name.toUpperCase() // want "`toUpperCase()` depends on the default locale"
    val b = name.capitalize() // want "`capitalize()` depends on the default locale"
    val c = name.uppercase()
    val d = name.toLowerCase(java.util.Locale.ROOT)
    return a + b + c + d
}
"#,
    );
}

#[test]
fn redundant_tostring_in_template() {
    example(
        "redundant-tostring-in-template",
        r#"
fun show(id: Int) = "id: ${id.toString()}, ${id.toString(16)}" // want "`toString()` is called by the template already"
"#,
    );
    let (text, _) = fixed("redundant-tostring-in-template", "fun f(id: Int) = \"${id.toString()}\"\n");
    assert_eq!(text, "fun f(id: Int) = \"${id}\"\n");
}

#[test]
fn redundant_template_braces() {
    example(
        "redundant-template-braces",
        r#"
fun greet(name: String) = "Hello, ${name}! ${name}s ${name.length}" // want "the braces around `name` are not needed"
"#,
    );
    let (text, _) = fixed("redundant-template-braces", "fun f(n: String) = \"a ${n} b\"\n");
    assert_eq!(text, "fun f(n: String) = \"a $n b\"\n");
}

#[test]
fn explicit_it_parameter() {
    example(
        "explicit-it-parameter",
        r#"
fun names(items: List<Item>) = items.map { it -> it.name } // want "`it` is the implicit name"

fun typed(items: List<Item>) = items.map { it: Item -> it.name }
"#,
    );
    let (text, _) = fixed("explicit-it-parameter", "val f = listOf(1).map { it -> it + 1 }\n");
    assert_eq!(text, "val f = listOf(1).map { it + 1 }\n");
}

#[test]
fn size_compared_with_zero() {
    example(
        "size-compared-with-zero",
        r#"
fun check(items: List<Int>, name: String): Boolean {
    if (items.size == 0) return false // want "tests for emptiness"
    if (name.length > 0) return true // want "tests for emptiness"
    if (0 != items.count()) return true // want "tests for emptiness"
    return items.size > 1
}
"#,
    );
}

#[test]
fn filter_before_predicate_call() {
    example(
        "filter-before-predicate-call",
        r#"
fun pick(items: List<Item>): Item? {
    val ready = items.filter { it.ready }.first() // want "`filter { ... }.first()` builds a list"
    val count = items.filter { it.ready }.count() // want "`filter { ... }.count()`"
    val all = items.filter { it.ready }.map { it.name }
    return items.firstOrNull { it.ready }
}
"#,
    );
}

#[test]
fn map_then_filter_not_null() {
    example(
        "map-then-filter-not-null",
        r#"
fun parse(items: List<String>) = items.map { it.toIntOrNull() }.filterNotNull() // want "`map { ... }.filterNotNull()` is `mapNotNull"

fun parsed(items: List<String>) = items.mapNotNull { it.toIntOrNull() }
"#,
    );
}

#[test]
fn array_of_boxed_primitives() {
    example(
        "array-of-boxed-primitives",
        r#"
fun sums(values: Array<Int>, names: Array<String>, longs: LongArray): Long = 0 // want "`Array<Int>` boxes every element"
"#,
    );
}

#[test]
fn inline_without_function_parameter() {
    example(
        "inline-without-function-parameter",
        r#"
inline fun square(x: Int) = x * x // want "`square` is `inline` without a function parameter"
inline fun <reified T> typeName() = T::class.simpleName
inline fun repeatTwice(block: () -> Unit) { block(); block() }
inline fun String.applyTo(block: String.() -> Unit) = block()
"#,
    );
}

#[test]
fn protected_in_final_class() {
    example(
        "protected-in-final-class",
        r#"
class Final {
    protected fun hook() {} // want "`hook` is `protected` in a type that has no subclasses"
    protected val state = 1 // want "`state` is `protected`"
}

open class Open {
    protected open fun hook() {}
}

class Child : Open() {
    override fun hook() {}
}

object Single {
    protected fun hook() {} // want "`hook` is `protected`"
}
"#,
    );
}

#[test]
fn mutable_data_class_property() {
    example(
        "mutable-data-class-property",
        r#"
data class Point(val x: Int, var y: Int) // want "`y` is a `var` in a data class"
class Plain(var x: Int)
"#,
    );
}

#[test]
fn mutable_global_state() {
    example(
        "mutable-global-state",
        r#"
var counter = 0 // want "`counter` is global state that any code can change"
private var hidden = 0

object Settings {
    var debug = false // want "`debug` is global state"
    val name = "x"
    var level = 1
        private set
}

class Instance {
    var value = 0
}
"#,
    );
}

#[test]
fn class_naming() {
    example(
        "class-naming",
        r#"
class httpClient // want "`httpClient` is not in upper camel case"
class Http_Client // want "`Http_Client` is not in upper camel case"
object Registry
typealias handler = () -> Unit // want "`handler` is not in upper camel case"
"#,
    );
}

#[test]
fn function_naming() {
    example(
        "function-naming",
        r#"
fun LoadUser() = 1 // want "`LoadUser` is not in lower camel case"
fun load_user() = 1 // want "`load_user` is not in lower camel case"
fun loadUser() = 1
fun `loads the user`() = 1
fun Point(x: Int): Point = Point(x, 0)
@Composable
fun Greeting() {}
"#,
    );
}

#[test]
fn constant_naming() {
    example(
        "constant-naming",
        r#"
const val maxRetries = 3 // want "the constant `maxRetries` is not in upper case"
const val MAX_RETRIES = 3
val lowercase = 1
"#,
    );
}

#[test]
fn todo_comment() {
    example_where_comments_matter(
        "todo-comment",
        r#"
fun later() {
    // TODO: handle errors // want "comment"
    /* FIXME later */ work() // want "comment"
    // TODOS are not markers
    work()
}
"#,
    );
}

#[test]
fn empty_block() {
    example_where_comments_matter(
        "empty-block",
        r#"
fun run(x: Int) {
    if (x > 0) {} else { // want "the if branch is empty"
        work()
    }
    while (poll()) { } // want "the loop body is empty"
    for (i in 0..x) {
        // Waiting on purpose.
    }
    try {
        work()
    } finally {} // want "the finally block is empty"
}

fun intended() {}
"#,
    );
}

#[test]
fn duplicated_string_literal() {
    example(
        "repeated-string-literal",
        r#"
fun keys(map: Map<String, Int>): Int {
    val a = map["user.settings.theme"] ?: 0 // want "is written 3 times"
    val b = map["user.settings.theme"] ?: 1
    val c = map["user.settings.theme"] ?: 2
    val d = map["short"] ?: map["short"] ?: map["short"] ?: 3
    return a + b + c + d
}
"#,
    );
}

#[test]
fn throw_instead_of_require() {
    example(
        "throw-instead-of-require",
        r#"
fun withdraw(amount: Int, open: Boolean) {
    if (amount < 0) throw IllegalArgumentException("negative") // want "this `if` and `throw` say `require`"
    if (!open) { // want "say `check`"
        throw IllegalStateException("closed")
    }
    if (amount > 10) throw UnsupportedOperationException()
}
"#,
    );
}

#[test]
fn unnecessary_let() {
    example(
        "unnecessary-let",
        r#"
fun save(user: User?, name: String) {
    user?.let { it.save() } // want "`let` only calls a member on its argument"
    name.let { value -> value.trim() } // want "`let` only calls a member"
    user?.let { store(it) }
    user?.let { it.copy(name = it.name) }
}
"#,
    );
}

#[test]
fn exception_name_suffix() {
    example(
        "exception-name-suffix",
        r#"
class Timeout(message: String) : RuntimeException(message) // want "the exception class `Timeout` does not end in `Exception` or `Error`"
class TimeoutException(message: String) : RuntimeException(message)
class Broken : IllegalStateException() // want "the exception class `Broken`"
class Plain : Base()
"#,
    );
}
