class First {
    fun broken() {
        if (x) {
            println("missing closer")
    }

    fun intact() = 1
}

fun after() {
    println("still parsed")
}
