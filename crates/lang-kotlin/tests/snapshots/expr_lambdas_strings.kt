fun lambdas(items: List<String>) {
    items.forEach { println(it) }
    items.mapIndexed { index, value -> "$index=$value" }
    items.fold(0) { acc, s -> acc + s.length }
    val typed = { x: Int, y: Int -> x + y }
    val destructured = mapOf(1 to 2).map { (key, value) -> key + value }
    val unit = { -> }
    val fn: (Int) -> Unit = { n: Int -> println(n) }
    val withFunctionParam = { f: (Int) -> Int -> f(1) }
    run outer@{
        items.forEach inner@{
            if (it.isEmpty()) return@inner
            if (it == "stop") return@outer
        }
    }
    loop@ for (i in 0..10) {
        if (i == 5) break@loop
        if (i % 2 == 0) continue@loop
    }
    val obj = object : Runnable {
        override fun run() {}
    }
    synchronized(this) { }
    thread(start = true) { }
}

fun strings(name: String, count: Int) {
    val simple = "plain text with \"escapes\" and A"
    val template = "Hello, $name! You have ${count + 1} messages, ${if (count > 0) "some" else "none"}."
    val nested = "outer ${"inner ${name.length}"} done"
    val raw = """
        |raw $name
        |no \escapes ${'$'}
    """.trimMargin()
    val quotes = """ends with quote""""
    val dollars = $$"literal $name and $${name}"
    val thisRef = "value: $this"
    val char = 'c'
    val escapedChar = '\n'
    val unicodeChar = 'é'
    val numbers = listOf(1, 1_000, 0xFF, 0b1010, 1L, 2u, 3uL, 1.5, 1e10, 2.5f, .5, 1.0E-3F)
}
