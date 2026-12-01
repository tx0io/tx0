mod common;

use common::{example, fixed};

#[test]
fn duplicate_if_condition() {
    example(
        "duplicate-if-condition",
        r#"
fun describe(code: Int, flag: Boolean): String {
    return if (code == 1) {
        "one"
    } else if (flag) {
        "flag"
    } else if (code == 1) { // want "the condition `code == 1` repeats an earlier one"
        "again"
    } else if (next() == 1) {
        "call"
    } else if (next() == 1) {
        "call again"
    } else {
        "other"
    }
}
"#,
    );
}

#[test]
fn duplicate_when_condition() {
    example(
        "duplicate-when-condition",
        r#"
fun describe(code: Int, x: Any): String = when (code) {
    1 -> "one"
    2, 3 -> "few"
    1 -> "again" // want "the condition `1` repeats an earlier entry"
    in 4..9 -> "some"
    else -> when (x) {
        is String -> "string"
        is String -> "twice" // want "the condition `is String` repeats"
        else -> "other"
    }
}
"#,
    );
}

#[test]
fn identical_if_branches() {
    example(
        "identical-if-branches",
        r#"
fun run(fast: Boolean, x: Int) {
    if (fast) { // want "both branches of the `if` are the same"
        work(x)
    } else {
        work(x)
    }
    val y = if (fast) x + 1 else x + 1 // want "both branches of the `if` are the same"
    if (fast) work(x) else work(x + 1)
    if (fast) { } else { }
}
"#,
    );
}

#[test]
fn constant_condition() {
    example(
        "literal-boolean-condition",
        r#"
fun loop() {
    if (false) { debug() } // want "the condition is always `false`"
    if (true) println("always") // want "the condition is always `true`"
    while (false) { work() } // want "the loop condition is always `false`"
    while (true) { if (done()) break }
}
"#,
    );
}

#[test]
fn empty_range() {
    example(
        "empty-range",
        r#"
fun count() {
    for (i in 10..0) println(i) // want "`10 .. 0` is empty"
    for (i in 0 downTo 10) println(i) // want "`0 downTo 10` is empty"
    for (i in 10 downTo 0) println(i)
    for (i in 0..10) println(i)
    for (i in 5 until 1) println(i) // want "`5 until 1` is empty"
}
"#,
    );
}

#[test]
fn loop_past_last_index() {
    example(
        "loop-past-last-index",
        r#"
fun print(items: List<String>, name: String) {
    for (i in 0..items.size) println(items[i]) // want "`0..items.size` includes `items.size`"
    for (i in 0..name.length) println(name[i]) // want "includes `name.length`"
    for (i in 0..items.size - 1) println(items[i])
    for (i in 0 until items.size) println(items[i])
    for (i in items.indices) println(items[i])
}
"#,
    );
}

#[test]
fn unreachable_code() {
    example(
        "unreachable-code",
        r#"
fun check(x: Int): Int {
    if (x < 0) {
        throw IllegalArgumentException("negative")
        println("never") // want "this code never runs: it follows `throw`"
    }
    for (i in 0..x) {
        if (i == 3) {
            break
            println("never") // want "this code never runs: it follows `break`"
        }
    }
    listOf(1).forEach {
        return@forEach
        println(it) // want "this code never runs: it follows `return`"
    }
    return x
}
"#,
    );
}

#[test]
fn return_in_finally() {
    example(
        "return-in-finally",
        r#"
fun read(): Int {
    try {
        return load()
    } finally {
        cleanup()
        return -1 // want "`return` in `finally` discards any exception"
    }
}

fun loop() {
    for (i in 0..3) {
        try {
            work()
        } finally {
            for (j in 0..3) {
                if (j == 1) break
            }
            listOf(1).forEach { return@forEach }
            continue // want "`continue` in `finally` discards"
        }
    }
}
"#,
    );
}

#[test]
fn throw_in_finally() {
    example(
        "throw-in-finally",
        r#"
fun close(stream: java.io.InputStream) {
    try {
        stream.read()
    } finally {
        if (broken()) throw IllegalStateException("broken") // want "a `throw` in `finally` replaces"
        try {
            stream.close()
        } catch (e: java.io.IOException) {
            log(e)
        }
    }
}
"#,
    );
}

#[test]
fn single_branch_when() {
    example(
        "single-branch-when",
        r#"
fun handle(event: Any) {
    when (event) { // want "this `when` has a single branch"
        is String -> println(event)
    }
    when (event) {
        is String -> println(event)
        else -> println("other")
    }
    val size = when (event) {
        is String -> event.length
        else -> 0
    }
}
"#,
    );
}

#[test]
fn collapsible_if() {
    example(
        "collapsible-if",
        r#"
fun handle(a: Boolean, b: Boolean) {
    if (a) {
        if (b) { // want "this `if` can be merged with the enclosing one"
            work()
        }
    }
    if (a) {
        if (b) work() else rest()
    }
    if (a) {
        if (b) work()
        log()
    }
}
"#,
    );
}

#[test]
fn boolean_literal_branches() {
    example(
        "if-yields-boolean-literals",
        r#"
fun flags(ready: Boolean, count: Int): Boolean {
    val a = if (ready) true else false // want "the `if` gives its condition"
    val b = if (count > 0) { false } else { true } // want "the `if` gives the negation of its condition"
    val c = if (ready) true else count > 0
    return a && b && c
}
"#,
    );
    let (text, _) = fixed("if-yields-boolean-literals", "fun f(n: Int) = if (n > 0) false else true\n");
    assert_eq!(text, "fun f(n: Int) = !(n > 0)\n");
}

#[test]
fn collection_modified_while_iterating() {
    example(
        "mutation-during-iteration",
        r#"
fun prune(items: MutableList<Item>, other: MutableList<Item>) {
    for (item in items) {
        if (item.done) items.remove(item) // want "`items` is changed while it is being iterated"
        other.add(item)
    }
    items.forEach {
        if (it.done) items.add(it) // want "`items` is changed while it is being iterated"
    }
    for (item in items) {
        if (item.done) {
            items.remove(item)
            break
        }
    }
    items.removeAll { it.done }
}
"#,
    );
}

#[test]
fn return_from_for_each() {
    example(
        "return-from-for-each",
        r#"
fun scan(items: List<Int>): Int {
    items.forEach {
        if (it < 0) return // want "this `return` leaves the enclosing function"
    }
    items.forEach {
        if (it < 0) return@forEach
    }
    items.forEach { if (it == 0) return 0 }
    items.map { if (it < 0) fun() { return } }
    return 1
}
"#,
    );
}

#[test]
fn loop_ends_in_first_pass() {
    example(
        "loop-ends-in-first-pass",
        r#"
fun first(items: List<Int>): Int? {
    for (item in items) {
        log(item)
        return item // want "the `for` loop always stops here in its first pass"
    }
    while (true) {
        val line = read() ?: continue
        return line.length
    }
    for (item in items) {
        if (item > 0) return item
    }
    while (ready()) {
        work()
        break // want "the `while` loop always stops here"
    }
    return null
}
"#,
    );
}

#[test]
fn duplicate_when_branch() {
    example(
        "duplicate-when-branch",
        r#"
fun handle(code: Int) {
    when (code) {
        1 -> {
            log("start")
            start()
        }
        2 -> stop()
        3 -> { // want "this branch does the same as an earlier one"
            log("start")
            start()
        }
        4 -> stop()
        else -> {}
    }
}
"#,
    );
}

#[test]
fn else_after_return() {
    example(
        "else-after-return",
        r#"
fun sign(x: Int): Int {
    if (x < 0) {
        return -1
    } else { // want "the `if` branch always leaves, so this `else` is not needed"
        log(x)
    }
    val y = if (x > 0) return 1 else 2
    if (x == 0) {
        log(x)
    } else {
        log(y)
    }
    return y
}
"#,
    );
}

#[test]
fn misleading_if_indentation() {
    example(
        "misleading-if-indentation",
        r#"
fun start(ready: Boolean) {
    if (ready)
        launch()
        report() // want "this statement is indented as part of the `if` above, but always runs"
    if (ready)
        launch()
    report()
    if (ready) launch()
    report()
}
"#,
    );
}

#[test]
fn postfix_increment_assigned_back() {
    example(
        "postfix-increment-assigned-back",
        r#"
fun count(): Int {
    var n = 0
    n = n++ // want "`n = n++` leaves the variable unchanged"
    var m = 0
    m = n++
    return n + m
}
"#,
    );
}

#[test]
fn unconditional_self_call() {
    example(
        "unconditional-self-call",
        r#"
class Box(private val items: List<Int>) {
    fun size(): Int = size() // want "`size` calls itself with the same arguments and never returns"

    fun get(index: Int): Int {
        return get(index) // want "`get` calls itself"
    }

    fun count(n: Int): Int = if (n == 0) 0 else count(n - 1)

    fun find(x: Int): Int = find(x + 1)
}

inline fun <T : Any> adapter(crossinline decode: (String) -> T, crossinline encode: (T) -> String) =
    object : ColumnAdapter<T, String> {
        override fun decode(databaseValue: String): T = decode(databaseValue)
        override fun encode(value: T): String = encode(value)
    }

fun newAsyncListener(onComplete: (AsyncEvent) -> Unit) = object : AsyncListener {
    override fun onComplete(event: AsyncEvent) = onComplete(event)
}

fun run(block: () -> Unit) {
    val handle = { e: Int -> println(e) }
    val task = object : Task {
        override fun handle(e: Int) = handle(e)
    }
    task.handle(1)
    block()
}

fun twice(twice: () -> Unit) = twice()
"#,
    );
}

#[test]
fn invalid_regex() {
    example(
        "invalid-regex",
        r#"
import java.util.regex.Pattern

val a = Regex("[a-z") // want "this regular expression does not compile"
val b = "(".toRegex() // want "does not compile"
val c = Pattern.compile("x{2,1}") // want "does not compile"
val d = Regex("[a-z]+")
val e = Regex("$prefix(")
val f = "a+".toRegex(RegexOption.IGNORE_CASE)
val g = Regex("(", RegexOption.LITERAL)
"#,
    );
}

#[test]
fn regex_duplicate_alternative() {
    example(
        "regex-duplicate-alternative",
        r#"
val images = Regex("\\.(png|jpg|png)$") // want "an alternative of this regular expression repeats an earlier one"
val fine = Regex("\\.(png|jpg|gif)$")
"#,
    );
}

#[test]
fn regex_empty_repeat() {
    example(
        "regex-empty-repeat",
        r#"
val words = Regex("(a*)*b") // want "a repetition repeats a part that can match nothing"
val fine = Regex("(a+)*b")
val optional = Regex("(a*)?b")
"#,
    );
}

#[test]
fn regex_unmatched_backreference() {
    example(
        "regex-unmatched-backreference",
        r#"
val twice = Regex("(a)\\2") // want "refers to a group that is not defined before it"
val early = "\\1(a)".toRegex() // want "never matches"
val fine = Regex("(a)\\1")
"#,
    );
}

#[test]
fn regex_impossible_lookahead() {
    example(
        "regex-impossible-lookahead",
        r#"
val never = Regex("(?=a)b") // want "a lookahead contradicts the character after it"
val also = Regex("(?!a)a") // want "never matches"
val fine = Regex("(?=a)a")
val folded = Regex("(?=A)a", RegexOption.IGNORE_CASE)
"#,
    );
}

#[test]
fn regex_unmatchable_anchor() {
    example(
        "regex-unmatchable-anchor",
        r#"
val never = Regex("a^b") // want "an anchor of this regular expression stands where it can never match"
val end = Regex("a\$b") // want "can never match"
val lines = Regex("a$\\n^b", RegexOption.MULTILINE)
val fine = Regex("^ab$")
"#,
    );
}

#[test]
fn regex_anchor_binds_one_alternative() {
    example(
        "regex-anchor-binds-one-alternative",
        r#"
val answer = Regex("^yes|no") // want "`^` applies to one alternative only"
val ending = Regex("yes|no$") // want "`$` applies to one alternative only"
val fine = Regex("^(yes|no)$")
val both = Regex("^yes$|^no$")
"#,
    );
}

#[test]
fn regex_possessive_starves() {
    example(
        "regex-possessive-starves",
        r#"
val never = Regex(".*+x") // want "a possessive quantifier takes the character that follows it"
val digits = Regex("\\d++5") // want "never matches"
val fine = Regex("[a-z]*+1")
"#,
    );
}
