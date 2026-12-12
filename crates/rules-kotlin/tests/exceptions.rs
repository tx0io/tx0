mod common;

use common::{example, example_where_comments_matter, fixed};

#[test]
fn empty_catch() {
    example_where_comments_matter(
        "empty-catch",
        r#"
fun read() {
    try {
        load()
    } catch (e: java.io.IOException) {} // want "the exception is caught and dropped"
    try {
        load()
    } catch (e: java.io.IOException) {
        // The cache is optional.
    }
    try {
        load()
    } catch (ignored: Exception) {
    }
    try {
        load()
    } catch (e: Exception) {
        log(e)
    }
}
"#,
    );
}

#[test]
fn catch_throwable() {
    example(
        "catch-throwable",
        r#"
fun run() {
    try { work() } catch (t: Throwable) { log(t) } // want "catching `Throwable` also catches errors"
    try { work() } catch (e: Error) { log(e) } // want "catching `Error` also catches"
    try { work() } catch (t: Throwable) { log(t); throw t }
    try { work() } catch (e: java.io.IOException) { log(e) }
}
"#,
    );
}

#[test]
fn catch_generic_exception() {
    example(
        "catch-generic-exception",
        r#"
fun run() {
    try { work() } catch (e: Exception) { log(e) } // want "catching `Exception` handles every failure"
    try { work() } catch (e: RuntimeException) { throw IllegalStateException(e) }
    try { work() } catch (e: java.io.IOException) { log(e) }
}
"#,
    );
}

#[test]
fn catch_programming_error() {
    example(
        "catch-programming-error",
        r#"
fun first(items: List<String>): String? {
    try {
        return items[0].trim()
    } catch (e: IndexOutOfBoundsException) { // want "catching `IndexOutOfBoundsException` hides a bug"
        return null
    } catch (e: NullPointerException) { // want "catching `NullPointerException` hides a bug"
        return null
    } catch (e: IllegalStateException) {
        return null
    }
}
"#,
    );
}

#[test]
fn generic_exception_thrown() {
    example(
        "unspecific-exception-raised",
        r#"
fun find(id: Int): String {
    if (id < 0) throw Exception("negative") // want "throwing `Exception` leaves callers"
    if (id == 0) throw RuntimeException() // want "throwing `RuntimeException`"
    if (id > 9) throw IllegalArgumentException("too big")
    return "x"
}
"#,
    );
}

#[test]
fn catch_that_only_rethrows() {
    example(
        "catch-that-only-rethrows",
        r#"
fun read() {
    try {
        load()
    } catch (e: java.io.IOException) { // want "the `catch` only throws the exception again"
        throw e
    }
    try {
        load()
    } catch (e: java.io.FileNotFoundException) {
        throw e
    } catch (e: java.io.IOException) {
        log(e)
    }
}
"#,
    );
}

#[test]
fn lost_exception_cause() {
    example(
        "lost-exception-cause",
        r#"
fun config(path: String): String {
    try {
        return read(path)
    } catch (e: java.io.IOException) {
        throw ConfigException("cannot read $path") // want "the new exception drops the caught `e`"
    }
}

fun kept(path: String): String {
    try {
        return read(path)
    } catch (e: java.io.IOException) {
        throw ConfigException("cannot read $path", e)
    }
}
"#,
    );
}

#[test]
fn print_stack_trace() {
    example(
        "print-stack-trace",
        r#"
fun run() {
    try {
        work()
    } catch (e: Exception) {
        e.printStackTrace() // want "the exception goes to standard error"
        e.printStackTrace(System.out)
    }
}
"#,
    );
}

#[test]
fn exception_not_thrown() {
    example(
        "exception-not-thrown",
        r#"
fun check(open: Boolean): Exception {
    if (!open) {
        IllegalStateException("closed") // want "`IllegalStateException` is created but not thrown"
    }
    val error = IllegalArgumentException("x")
    val value = runCatching { work() }.getOrElse { IllegalStateException("wrapped") }
    return IllegalStateException("returned")
}

@Composable
fun Screen(failed: Boolean) {
    if (failed) {
        NetworkError(onRetry = {})
        ValidationException("shown")
    }
    AssertionError("x") // want "`AssertionError` is created but not thrown"
    ParseError("y") // want "`ParseError` is created but not thrown"
}

@Composable
fun NetworkError(onRetry: () -> Unit) {}

fun ValidationException(text: String) {}

class ParseError(message: String) : Exception(message)
"#,
    );
}

#[test]
fn todo_call() {
    example(
        "todo-call",
        r#"
fun later(): Int = TODO() // want "`TODO()` throws `NotImplementedError`"

fun soon(): Int {
    TODO("write it") // want "`TODO()` throws"
}
"#,
    );
}

#[test]
fn exit_outside_main() {
    example(
        "exit-outside-main",
        r#"
import kotlin.system.exitProcess

fun fail(message: String): Nothing {
    System.err.println(message)
    exitProcess(1) // want "`exitProcess` ends the process outside `main`"
}

fun main(args: Array<String>) {
    if (args.isEmpty()) exitProcess(2)
    System.exit(0)
}
"#,
    );
}

#[test]
fn explicit_garbage_collection() {
    example(
        "explicit-garbage-collection",
        r#"
fun free() {
    System.gc() // want "an explicit garbage collection"
    Runtime.getRuntime().gc() // want "an explicit garbage collection"
    cache.gc()
}
"#,
    );
}

#[test]
fn equals_without_hashcode() {
    example(
        "equals-without-hashcode",
        r#"
class Point(val x: Int, val y: Int) {
    override fun equals(other: Any?): Boolean = other is Point && other.x == x && other.y == y // want "`equals` is overridden without `hashCode`"
}

class Id(val value: Int) {
    override fun hashCode() = value
}

object Single {
    override fun equals(other: Any?) = other === this
}

class Both(val value: Int) {
    override fun equals(other: Any?) = other is Both && other.value == value
    override fun hashCode() = value
}
"#,
    );
}

#[test]
fn equals_overload() {
    example(
        "equals-with-narrow-parameter",
        r#"
class Point(val x: Int) {
    fun equals(other: Point): Boolean = other.x == x // want "`equals(Point)` overloads `equals(Any?)`"
    override fun equals(other: Any?): Boolean = other is Point && equals(other)
    override fun hashCode() = x
}
"#,
    );
}

#[test]
fn self_recursive_equals_or_tostring() {
    example(
        "self-recursive-equals-or-tostring",
        r#"
class Name(val value: String) {
    override fun equals(other: Any?): Boolean = this == other // want "`equals` calls itself here"
    override fun hashCode() = value.hashCode()
    override fun toString() = "Name($this)" // want "`toString` calls itself here"
}

class Fine(val value: String) {
    override fun equals(other: Any?): Boolean = this === other || other is Fine && other.value == value
    override fun hashCode() = value.hashCode()
    override fun toString() = "Fine($value)"
}
"#,
    );
}

#[test]
fn recursive_property_accessor() {
    example(
        "recursive-property-accessor",
        r#"
class Person {
    var name: String = ""
        set(value) {
            name = value.trim() // want "the setter assigns `name` itself"
        }
    val size: Int
        get() = size + 1 // want "the getter reads `size` itself"
    val Int.twice: Int
        get() = twice
    var age: Int = 0
        set(value) {
            field = value.coerceAtLeast(0)
        }
    val label: String
        get() {
            val name = "local"
            return name
        }
}
"#,
    );
}

#[test]
fn has_next_calls_next() {
    example(
        "has-next-calls-next",
        r#"
class Lines(private val source: Iterator<String>) : Iterator<String> {
    override fun hasNext(): Boolean = next() != null // want "`hasNext` calls `next`"
    override fun next(): String = source.next()
}
"#,
    );
}

#[test]
fn data_class_array_property() {
    example(
        "data-class-array-property",
        r#"
data class Packet(
    val id: Int,
    val payload: ByteArray, // want "the generated `equals` compares the array `payload`"
    val tags: Array<String>, // want "compares the array `tags`"
)

data class Checked(val payload: ByteArray) {
    override fun equals(other: Any?) = other is Checked && other.payload.contentEquals(payload)
    override fun hashCode() = payload.contentHashCode()
}
"#,
    );
}

#[test]
fn array_to_string() {
    example(
        "array-to-string",
        r#"
fun show(ids: IntArray, names: List<String>) {
    val local = arrayOf("a", "b")
    println("ids: $ids") // want "`ids` is an array"
    println(local.toString()) // want "`local` is an array"
    println("names: $names")
    println(ids.contentToString())
}
"#,
    );
}

#[test]
fn array_equality() {
    example(
        "array-equality",
        r#"
fun same(a: ByteArray, b: ByteArray, c: List<Int>, d: List<Int>): Boolean {
    if (a == b) return true // want "`==` compares the identity of arrays"
    if (a.equals(b)) return true // want "`equals` compares the identity of arrays"
    if (c == d) return true
    return a.contentEquals(b)
}
"#,
    );
}

#[test]
fn throw_in_equals_hashcode_tostring() {
    example(
        "throw-in-equals-hashcode-tostring",
        r#"
class Key(val id: Int) {
    override fun hashCode(): Int = throw UnsupportedOperationException("no") // want "`hashCode` throws, which its callers do not expect"

    override fun toString(): String {
        if (id < 0) throw IllegalStateException("negative") // want "`toString` throws"
        return "Key($id)"
    }

    override fun equals(other: Any?): Boolean {
        val parsed = try { parse() } catch (e: Exception) { throw IllegalStateException(e) }
        return other is Key && other.id == id
    }

    fun check() {
        throw IllegalStateException("fine here")
    }
}
"#,
    );
}

#[test]
fn null_pointer_exception_thrown() {
    example(
        "npe-thrown-by-hand",
        r#"
fun name(user: User?): String {
    if (user == null) throw NullPointerException("user") // want "a `NullPointerException` is thrown by hand"
    return requireNotNull(user.name)
}
"#,
    );
}

#[test]
fn null_check_in_require() {
    example(
        "null-check-in-require",
        r#"
fun load(config: Config?, port: Int?) {
    require(config != null) // want "`requireNotNull` says what `require(... != null)` checks"
    check(null != port) // want "`checkNotNull` says what `check(... != null)` checks"
    require(port!! > 0)
    val c = requireNotNull(config)
}
"#,
    );
}

#[test]
fn exception_without_message() {
    example(
        "exception-without-message",
        r#"
fun parse(text: String): Int {
    if (text.isEmpty()) throw IllegalArgumentException() // want "`IllegalArgumentException` is thrown without a message"
    if (text == "x") throw IllegalStateException("x is not a number")
    throw UnsupportedOperationException() // want "`UnsupportedOperationException` is thrown without a message"
}
"#,
    );
}

#[test]
fn type_check_in_catch() {
    example(
        "type-check-in-catch",
        r#"
fun fetch() {
    try {
        load()
    } catch (e: Exception) {
        if (e is java.io.IOException) retry() // want "the type of `e` is tested inside `catch`"
        log(e)
    }
    try {
        load()
    } catch (e: java.io.IOException) {
        retry()
    }
}
"#,
    );
}

#[test]
fn throw_state_exception() {
    example(
        "throw-state-exception",
        r#"
fun state(ready: Boolean) {
    if (!ready) throw IllegalStateException("not ready") // want "`error(...)` throws this exception"
    throw IllegalStateException("broken", cause())
}
"#,
    );
    let (text, _) =
        fixed("throw-state-exception", "fun f(): Nothing = throw IllegalStateException(\"no $x\")\n");
    assert_eq!(text, "fun f(): Nothing = error(\"no $x\")\n");
}

#[test]
fn catch_after_broader_catch() {
    example(
        "catch-after-broader-catch",
        r#"
fun load() {
    try {
        read()
    } catch (e: Exception) {
        log(e)
    } catch (e: java.io.IOException) { // want "`IOException` is caught by the earlier `catch` for `Exception`"
        retry()
    }
    try {
        read()
    } catch (e: java.io.IOException) {
        retry()
    } catch (e: Exception) {
        log(e)
    }
    try {
        read()
    } catch (e: IllegalArgumentException) {
        log(e)
    } catch (e: NumberFormatException) { // want "`NumberFormatException` is caught by the earlier `catch` for `IllegalArgumentException`"
        log(e)
    }
}
"#,
    );
}

#[test]
fn constant_hash_code() {
    example(
        "constant-hash-code",
        r#"
class Key(val id: Int) {
    override fun hashCode(): Int = 42 // want "every object has the same hash code"
}

class Other(val id: Int) {
    override fun hashCode(): Int = id
}
"#,
    );
}

#[test]
fn equals_returns_constant() {
    example(
        "equals-ignores-argument",
        r#"
class Key(val id: Int) {
    override fun equals(other: Any?): Boolean = true // want "`equals` returns `true` whatever it is given"
}

class Other(val id: Int) {
    override fun equals(other: Any?): Boolean {
        return false // want "`equals` returns `false`"
    }
}

class Real(val id: Int) {
    override fun equals(other: Any?): Boolean = other is Real && other.id == id
}
"#,
    );
}

#[test]
fn jvm_assert_call() {
    example(
        "jvm-assert-call",
        r#"
fun check(x: Int) {
    assert(x > 0) // want "`assert` does nothing unless the JVM runs with `-ea`"
    require(x > 0)
}
"#,
    );
}

#[test]
fn equals_unchecked_cast() {
    example(
        "equals-unchecked-cast",
        r#"
class Point(val x: Int, val y: Int) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        other as Point // want "`other as Point` throws when `other` is of another type"
        return x == other.x && y == other.y
    }

    override fun hashCode() = 31 * x + y
}

class Checked(val x: Int) {
    override fun equals(other: Any?): Boolean {
        if (other !is Checked) return false
        return x == (other as Checked).x
    }

    override fun hashCode() = x
}

class SameClass(val x: Int) {
    override fun equals(other: Any?): Boolean {
        if (javaClass != other?.javaClass) return false
        other as SameClass
        return x == other.x
    }

    override fun hashCode() = x
}

class ByWhen(val x: Int) {
    override fun equals(other: Any?): Boolean = when (other) {
        is ByWhen -> x == other.x
        else -> false
    }

    override fun hashCode() = x
}

class Other(val x: Int) {
    fun equals(other: Any?, strict: Boolean): Boolean = (other as Other).x == x
}
"#,
    );
}
