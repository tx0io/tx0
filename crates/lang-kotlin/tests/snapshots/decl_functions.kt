package functions

fun plain() {}

fun withDefaults(a: Int, b: String = "b", vararg rest: Long): Int = a

inline fun <reified T : Any> List<*>.firstOf(): T? = filterIsInstance<T>().firstOrNull()

fun String?.orBlank(): String = this ?: ""

fun <K, V> Map<K, V>.inverted(): Map<V, K> = entries.associate { (k, v) -> v to k }

suspend fun fetch(id: Long): Result<String> = runCatching { "x$id" }

infix fun Int.times(other: Int) = this * other

operator fun Point.plus(other: Point) = Point(x + other.x, y + other.y)

tailrec fun gcd(a: Int, b: Int): Int = if (b == 0) a else gcd(b, a % b)

fun higher(block: (Int, String) -> Unit, receiver: String.() -> Int, nullable: (() -> Unit)?) {}

fun <T> constrained(items: List<T>) where T : CharSequence, T : Comparable<T> {}

val String.lastChar: Char
    get() = this[length - 1]

val (() -> Unit).wrapped get() = this

fun `name with spaces`() = Unit

fun crossing(crossinline f: () -> Unit, noinline g: () -> Unit) {}

fun definitelyNonNull(x: T & Any) {}

fun anonymous() {
    val f = fun(x: Int): Int { return x * 2 }
    val g = fun Int.(): Int = this + 1
    local(f, g)
    fun local(a: Any, b: Any) = a == b
}
