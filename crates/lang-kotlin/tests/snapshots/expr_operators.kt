fun operators(a: Int, b: Int?, s: String?, list: List<Int>) {
    val x = a + 2 * 3 - 4 / 2 % 1
    val y = b ?: return
    val z = s?.length ?: 0
    val forced = s!!.length
    val inRange = a in 0..10 && a !in 20..<30
    val checks = s is String || s !is CharSequence
    val cast = list as? MutableList<Int>
    val sure = list as List<Number>
    val eq = a == b && a != y && s === null && s !== "x"
    val cmp = a < b!! && a <= 2 || a > 3 && a >= 4
    val infix = 1 shl 2 or 3 and 4 xor 5
    val pair = "k" to "v"
    val range = (1 until 10 step 2).reversed()
    val neg = -a + +b!! - (!true).compareTo(false)
    var i = 0
    i++
    --i
    i += 2
    i -= 1
    i *= 3
    i /= 2
    i %= 5
    val generic = listOf<Int>(1, 2)
    val ref = String::length
    val bound = list::size
    val classRef = Array<String>::class
    val ctor = ::Point
    val nullableRef = String?::plus
    val idx = list[0] + mapOf(1 to 2)[1]!!
    val chained = list
        .filter { it > 0 }
        ?.map { it * 2 }
        ?: emptyList()
    val longCondition = a > 0 &&
        b != null ||
        s == null
    val multiline = (a
        + b!!
        - 1)
}
