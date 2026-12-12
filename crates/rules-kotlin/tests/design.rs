mod common;

use common::{example, example_where_comments_matter, example_where_lines_matter, fixed};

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
    let (text, applicabilities) =
        fixed("var-could-be-val", "fun f(): Int {\n    var x = 1\n    return x\n}\n");
    assert_eq!(text, "fun f(): Int {\n    val x = 1\n    return x\n}\n");
    // an assignment under an annotation is not seen as a write yet, so the fix is not safe
    assert_eq!(applicabilities, vec![tx0_diagnostics::Applicability::Unsafe]);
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
    override fun toString() = format(1, 2) + ignored(true, 1) + configure { }
    private fun configure(block: StringBuilder.() -> Unit): String {
        val builder = StringBuilder()
        builder.block()
        return builder.toString()
    }
}

private fun Project.android(block: AndroidExtension.() -> Unit) {
    val ext = extensions.getByType(AndroidExtension::class.java)
    ext.block()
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

// the `;` is the empty body of the loop: without it, the next statement would be the body
fun spin(f: () -> Boolean) {
    while (f());
    for (i in 0..3);
    if (f()) println("x");  // want "the `;` is not needed"
    println("done")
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
    let (text, applicabilities) = fixed(
        "locale-dependent-case-conversion",
        "fun f(s: String?) = s?.toLowerCase() + s!!.decapitalize()\n",
    );
    assert_eq!(text, "fun f(s: String?) = s?.lowercase() + s!!.replaceFirstChar { it.lowercase() }\n");
    assert_eq!(applicabilities, [tx0_diagnostics::Applicability::Unsafe; 2]);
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

#[test]
fn parameter_naming() {
    example(
        "parameter-naming",
        r#"
fun send(
    user_id: Int, // want "the parameter `user_id` is not in lower camel case"
    Count: Int, // want "the parameter `Count`"
    retries: Int,
) {}

class Point(val x_pos: Int, val y: Int) // want "the parameter `x_pos`"

class Child : Base() {
    override fun send(user_id: Int) {}
}
"#,
    );
}

#[test]
fn local_variable_naming() {
    example(
        "local-variable-naming",
        r#"
fun total(items: List<Int>): Int {
    val item_count = items.size // want "the variable `item_count` is not in lower camel case"
    val Sum = items.sum() // want "the variable `Sum`"
    val (first, _) = Pair(1, 2)
    val ok = item_count + Sum
    return ok + first
}
"#,
    );
}

#[test]
fn property_naming() {
    example(
        "property-naming",
        r#"
class State {
    private val _items = mutableListOf<Int>()
    val items: List<Int> get() = _items
    var Count = 0 // want "the property `Count` is not in lower camel case"
    val max_size = 10 // want "the property `max_size`"
    companion object {
        val DEFAULT_SIZE = 10
    }
}

object Defaults {
    val MAX = 3
}
"#,
    );
}

#[test]
fn enum_entry_naming() {
    example(
        "enum-entry-naming",
        r#"
enum class Color {
    RED,
    DarkGreen,
    light_blue, // want "the enum entry `light_blue`"
    Blue_ish, // want "the enum entry `Blue_ish`"
}
"#,
    );
}

#[test]
fn package_naming() {
    example(
        "package-naming",
        r#"
package org.example.My_Project // want "the package `org.example.My_Project` is not all lower case"

class A
"#,
    );
    example("package-naming", "package org.example.project\n\nclass A\n");
}

#[test]
fn wildcard_import() {
    example(
        "star-import",
        r#"
import kotlinx.coroutines.* // want "every name of `kotlinx.coroutines` is imported"
import java.io.File

val f = File("a")
"#,
    );
}

#[test]
fn abstract_class_without_abstract_member() {
    example(
        "abstract-class-without-abstract-member",
        r#"
abstract class Helper { // want "`Helper` is abstract but declares no abstract member"
    fun help() = 1
}

abstract class Shape {
    abstract fun area(): Double
}

abstract class Screen : View() {
    fun draw() {}
}
"#,
    );
}

#[test]
fn empty_class_body() {
    example(
        "empty-class-body",
        r#"
class Marker {} // want "the body is empty"
object Token { } // want "the body is empty"
class Filled {
    val x = 1
}
class Plain
"#,
    );
    let (text, _) = fixed("empty-class-body", "class Marker {}\n");
    assert_eq!(text, "class Marker\n");
}

#[test]
fn override_only_calls_super() {
    example(
        "override-only-calls-super",
        r#"
class Child : Base() {
    override fun start() = super.start() // want "`start` only calls the function it overrides"

    override fun stop(force: Boolean) { // want "`stop` only calls the function it overrides"
        super.stop(force)
    }

    override fun pause(force: Boolean) {
        super.pause(!force)
    }

    override fun resume() {
        log("resume")
        super.resume()
    }

    @CallSuper
    override fun reset() = super.reset()
}
"#,
    );
}

#[test]
fn function_returns_constant() {
    example(
        "function-only-returns-literal",
        r#"
fun maxRetries() = 3 // want "`maxRetries` only returns `3`"
fun name(): String { // want "`name` only returns"
    return "service"
}
override fun id() = 4
fun now() = System.currentTimeMillis()
"#,
    );
}

#[test]
fn val_could_be_const() {
    example(
        "val-could-be-const",
        r#"
val TIMEOUT = 30 // want "`TIMEOUT` holds a literal and could be `const`"
const val LIMIT = 10
val label = "x" // want "`label` holds a literal"
val list = listOf(1)
object Config {
    val PORT = 8080 // want "`PORT` holds a literal"
    @JvmField val HOST = "h"
}
class Holder {
    val size = 3
}
"#,
    );
    let (text, _) = fixed("val-could-be-const", "val TIMEOUT = 30\n");
    assert_eq!(text, "const val TIMEOUT = 30\n");
}

#[test]
fn get_or_set_call_for_index() {
    example(
        "get-or-set-call-for-index",
        r#"
fun use(map: MutableMap<String, Int>, list: List<Int>, field: java.lang.reflect.Field, obj: Any) {
    val a = map.get("a") // want "`get` reads more naturally as `[key]`"
    map.set("b", 2) // want "`set` reads more naturally as `[key] = value`"
    val b = list.get(0) // want "`get` reads more naturally"
    val c = field.get(obj)
    val d = map["a"]
}
"#,
    );
}

#[test]
fn array_call_in_annotation() {
    example(
        "array-call-in-annotation",
        r#"
@Suppress(arrayOf("unused", "deprecation")) // want "`[...]` is the array literal of annotations"
fun a() {}

@Suppress(["unused"])
fun b() {}
"#,
    );
    let (text, _) = fixed("array-call-in-annotation", "@Ann(names = arrayOf(\"a\", \"b\"))\nfun a() {}\n");
    assert_eq!(text, "@Ann(names = [\"a\", \"b\"])\nfun a() {}\n");
}

#[test]
fn undocumented_public_declaration() {
    // Every variant that adds a class adds an undocumented one, so only layout changes apply.
    example_where_lines_matter(
        "undocumented-public-declaration",
        r#"
/** A user of the service. */
class User {
    fun name() = "n" // want "the public `name` has no documentation comment"

    /** The age in years. */
    fun age() = 3

    private fun secret() = 1

    override fun toString() = "User"
}

class Account // want "the public `Account` has no documentation comment"

internal class Hidden {
    fun hidden() = 1
}

private fun helper() = 1
"#,
    );
}

#[test]
fn documented_parameter_missing() {
    example_where_comments_matter(
        "documented-parameter-missing",
        r#"
/**
 * Sends a message.
 *
 * @param to the receiver
 * @param body the text
 * @param retries how often to try
 */
fun send(to: String, body: String) {} // want "the documentation describes a parameter `retries` that is not declared"

/**
 * @param T the element type
 * @param items the items
 */
fun <T> keep(items: List<T>) {}
"#,
    );
}

#[test]
fn deprecated_without_replacement() {
    example(
        "deprecated-without-replacement",
        r#"
@Deprecated("Use start") // want "the deprecation does not say what to use instead"
fun begin() {}

@Deprecated("Use start", ReplaceWith("start()"))
fun open() {}

@Deprecated("Gone", level = DeprecationLevel.HIDDEN)
fun old() {}
"#,
    );
}

#[test]
fn string_concatenation_in_loop() {
    example(
        "string-grown-in-loop",
        r#"
fun join(items: List<String>): String {
    var text = ""
    for (item in items) {
        text += item // want "`text` is copied in full on every pass of the loop"
    }
    var other: String = "start"
    items.forEach { other += it } // want "`other` is copied in full"
    var count = 0
    for (item in items) {
        count += item.length
    }
    var once = ""
    once += "x"
    return text + other + count + once
}
"#,
    );
}

#[test]
fn regex_compiled_in_loop() {
    example(
        "regex-compiled-in-loop",
        r#"
private val digits = Regex("[0-9]+")

fun count(lines: List<String>, pattern: String): Int {
    var n = 0
    for (line in lines) {
        if (Regex("[a-z]+").matches(line)) n++ // want "the pattern is compiled again on every pass of the loop"
        if (pattern.toRegex().matches(line)) n++
        if (digits.matches(line)) n++
    }
    return lines.count { "x+".toRegex().matches(it) } // want "the pattern is compiled again"
}
"#,
    );
}

#[test]
fn console_output() {
    example(
        "console-output",
        r#"
class Service {
    fun start() {
        println("starting") // want "`println` writes to the console"
        System.err.println("oops") // want "`System.err.println` writes to the console"
        logger.info("starting")
    }
}
"#,
    );
    example(
        "console-output",
        r#"
fun main() {
    println("hello")
}
"#,
    );
}

#[test]
fn filter_then_size() {
    example(
        "filter-then-size",
        r#"
fun done(items: List<Task>): Int {
    val a = items.filter { it.done }.size // want "`filter` builds a list only to count it"
    return a + items.count { it.done } + items.size
}
"#,
    );
}

#[test]
fn negated_is_empty() {
    example(
        "negated-emptiness-check",
        r#"
fun check(items: List<Int>, text: String): Boolean {
    if (!items.isEmpty()) return true // want "`isNotEmpty()` says this without the negation"
    return !text.isBlank() // want "`isNotBlank()` says this"
}
"#,
    );
    let (text, _) = fixed("negated-emptiness-check", "val items = listOf(1)\nval a = !items.isEmpty()\n");
    assert_eq!(text, "val items = listOf(1)\nval a = items.isNotEmpty()\n");
    // A class of the project may define only `isEmpty()`: no fix.
    let sink = "class Sink { fun isEmpty() = true }\nval sink = Sink()\nval a = !sink.isEmpty()\n";
    let report = tx0_rule::testing::run(
        &tx0_kotlin_rules::pack_with(Vec::new()),
        common::rule("negated-emptiness-check").as_ref(),
        sink,
    );
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].fix.is_none());
}

#[test]
fn commented_out_code() {
    let text = r#"
fun start() {
    // val retries = config.retries()
    // connect(retries)
    connect(3)
    // The server needs a moment (see the docs).
    // TODO: connect(5)
    run()

    // log.debug("started")
    stop()
}
"#;
    let rule = common::rule("code-in-comment");
    let pack = tx0_kotlin_rules::pack_with(Vec::new());
    let report = tx0_rule::testing::run(&pack, rule.as_ref(), text);
    let lines: Vec<usize> =
        report.findings.iter().map(|f| f.span.start).map(|s| text[..s as usize].lines().count()).collect();
    assert_eq!(lines, vec![3, 10], "{:?}", report.findings);
}

#[test]
fn let_returns_argument() {
    example(
        "let-returns-argument",
        r#"
fun pick(name: String?): String? {
    val a = name?.let { it } // want "gives back its argument unchanged"
    val b = name?.let { n -> n } // want "gives back its argument unchanged"
    val c = name?.let { it.trim() }
    return a ?: b ?: c
}
"#,
    );
}

#[test]
fn nested_implicit_it() {
    example(
        "nested-implicit-it",
        r#"
fun visible(groups: List<Group>): List<List<Item>> {
    val a = groups.map { it.items.filter { it.visible && it.size > 0 } } // want "this `it` hides the `it` of the enclosing lambda"
    val b = groups.map { group -> group.items.filter { it.visible } }
    val c = groups.map { listOf(1).map { it + 1 } }
    return a + b
}
"#,
    );
}

#[test]
fn local_shadows_outer_name() {
    example(
        "local-shadows-outer-name",
        r#"
fun clean(value: String, items: List<String>): String {
    val value = value.trim() // want "`value` hides a variable of the same name declared before it"
    val count = items.size
    items.forEach { count -> log(count) } // want "`count` hides a variable"
    items.forEach { item -> log(item) }
    return value
}

fun other(value: String) {
    val copy = value
}
"#,
    );
}

#[test]
fn empty_function_body() {
    example_where_comments_matter(
        "empty-function-body",
        r#"
class Handler {
    fun start() {} // want "`start` has an empty body"

    fun stop() {
        // Nothing to release.
    }

    override fun close() {}

    open fun hook() {}
}
"#,
    );
}

#[test]
fn public_mutable_collection() {
    example(
        "public-mutable-collection",
        r#"
class Cart {
    val items = mutableListOf<String>() // want "the public `items` lets callers change the collection"
    val prices: MutableMap<String, Int> = HashMap() // want "the public `prices` lets callers"
    private val hidden = mutableListOf<String>()
    val view: List<String> = hidden
}
"#,
    );
}

#[test]
fn mutable_collection_in_var() {
    example(
        "mutable-collection-in-var",
        r#"
class Cart {
    var items = mutableListOf<String>() // want "`items` is a `var` holding a mutable collection"
    val fixed = mutableListOf<String>()
    var replaced = listOf<String>()
}
"#,
    );
}

#[test]
fn object_for_single_method_interface() {
    example(
        "object-instead-of-lambda",
        r#"
val task = object : Runnable { // want "this `Runnable` can be a lambda"
    override fun run() {
        work()
    }
}
val other = object : Runnable {
    val count = 1
    override fun run() {}
}
"#,
    );
}

#[test]
fn for_each_over_range() {
    example(
        "for-each-over-range",
        r#"
fun run(n: Int) {
    (0 until n).forEach { work(it) } // want "a `for` loop over the range avoids creating it"
    (1..n).forEach { work(it) } // want "a `for` loop over the range"
    listOf(1, 2).forEach { work(it) }
}
"#,
    );
}

#[test]
fn sequence_converted_back_at_once() {
    example(
        "sequence-converted-back-at-once",
        r#"
fun copy(items: List<Int>): List<Int> {
    val a = items.asSequence().toList() // want "`asSequence()` is followed directly by a conversion back"
    return items.asSequence().filter { it > 0 }.toList() + a
}
"#,
    );
}

#[test]
fn indexed_loop_ignores_index() {
    example(
        "indexed-loop-ignores-index",
        r#"
fun show(items: List<String>) {
    items.forEachIndexed { _, item -> log(item) } // want "the index is ignored; `forEach` does the same"
    items.forEachIndexed { i, item -> log("$i $item") }
}
"#,
    );
}

#[test]
fn legacy_date_api() {
    example(
        "legacy-date-api",
        r#"
import java.util.Calendar
import java.util.Date

fun now(): Long {
    val a = Date() // want "`Date` is a legacy date type"
    val b = Calendar.getInstance() // want "`Calendar.getInstance` is a legacy date type"
    return a.time + b.timeInMillis + java.time.Instant.now().toEpochMilli()
}
"#,
    );
}

#[test]
fn enum_values_call() {
    example(
        "values-instead-of-entries",
        r#"
enum class Color { RED, GREEN }

fun names() = Color.values().map { it.name } // want "`Color.values()` copies the entries"

fun other() = Other.values()
"#,
    );
}

#[test]
fn number_format_without_locale() {
    example(
        "number-format-without-locale",
        r#"
fun show(price: Double, name: String) {
    val a = "%.2f".format(price) // want "numbers are formatted in the default locale of the device"
    val b = String.format("%d items", 3) // want "numbers are formatted in the default locale"
    val c = String.format(Locale.ROOT, "%d items", 3)
    val d = "%s".format(name)
}
"#,
    );
}

#[test]
fn dynamic_dependency_version() {
    example(
        "dynamic-dependency-version",
        r#"
plugins {
    id("com.example.plugin") version "1.+" // want "the version `1.+` changes with what the repository offers"
}

dependencies {
    implementation("com.squareup.okhttp3:okhttp:4.+") // want "the version `4.+`"
    implementation("org.example:lib:latest.release") // want "the version `latest.release`"
    implementation(group = "org.example", name = "other", version = "2.+") // want "the version `2.+`"
    implementation("org.example:pinned:1.2.3")
    testImplementation("org.example:lib") {
        version { strictly("3.+") } // want "the version `3.+`"
    }
}

val pattern = "a:b:1.+"
"#,
    );
}

#[test]
fn unclosed_stream_in_chain() {
    example(
        "unclosed-stream-in-chain",
        r#"
fun load(path: String, file: File, log: File, out: Writer): ByteArray {
    val bytes = FileInputStream(path).readBytes() // want "the stream opened by `FileInputStream` is never closed after `readBytes`"
    val first = file.bufferedReader().readLine() // want "the stream opened by `bufferedReader()` is never closed"
    FileWriter(log).write("done") // want "never closed after `write`"
    val text = FileReader(file).buffered().readText() // want "never closed"
    val page = URL(path).openStream().readBytes() // want "the stream opened by `openStream()`"
    val safe = FileInputStream(path).use { it.readBytes() }
    val whole = file.readBytes()
    PrintWriter(out).println("x")
    val json = parser.reader().readText()
    return bytes + safe + whole
}
"#,
    );
}
