suspend fun control(x: Any?, values: IntArray) {
    if (x == null) return
    if (x is String) println(x) else println("other")
    val kind = if (x is Int) {
        "int"
    } else if (x is Long) {
        "long"
    } else {
        "other"
    }
    when (x) {
        is String -> println(x.length)
        1, 2, 3 -> println("small")
        in 4..10 -> println("medium")
        !in values -> {}
        else -> println("unknown")
    }
    val description = when {
        x == null -> "null"
        x is Int && x > 0 -> "positive"
        else -> "other"
    }
    when (val y = compute()) {
        is Int if y > 0 -> println("positive")
        else -> {}
    }
    for (v in values) println(v)
    for ((index, value) in values.withIndex()) {
        println("$index: $value")
    }
    while (true) {
        break
    }
    do {
        val next = poll()
    } while (next != null)
    val result = try {
        risky()
    } catch (e: IllegalStateException) {
        null
    } catch (e: Exception) {
        throw RuntimeException(e)
    } finally {
        cleanup()
    }
    @Suppress("UNUSED_VARIABLE")
    val unused = 1
    @Suppress("ControlFlowWithEmptyBody")
    while (poll() != null) {}
    val message = x ?: throw IllegalArgumentException("x")
    coroutineScope {
        launch { delay(10) }
        val deferred = async { 42 }
        deferred.await()
    }
    if (x != null)
        println("next line body")
    else
        println("next line else")
    val value = 1
    val picked = if (x == null) 0 else value
    val data = picked
    ; ;
}
