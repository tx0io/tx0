@file:JvmName("Shapes")

package com.example.shapes

import kotlin.math.PI
import kotlin.collections.*
import java.util.Date as JDate

sealed interface Shape {
    val area: Double
}

data class Circle(val radius: Double) : Shape {
    override val area get() = PI * radius * radius
}

@JvmInline
value class Meters(val value: Double)

enum class Color(val rgb: Int) {
    RED(0xff0000),
    GREEN(0x00ff00) {
        override fun describe() = "green"
    },
    BLUE(0x0000ff);

    open fun describe() = name.lowercase()
}

abstract class Base<in T, out R : Any>(protected val name: String) where T : Comparable<T> {
    abstract fun convert(input: T): R

    constructor() : this("base")

    init {
        require(name.isNotEmpty())
    }

    companion object Factory {
        const val DEFAULT = "x"
        fun create(): Base<String, Int>? = null
    }

    inner class Inner
    object Nested : Runnable by Runnable({ }), Comparable<Nested> {
        override fun compareTo(other: Nested) = 0
    }
}

class Holder private constructor(private var count: Int = 0) {
    var size: Int = 0
        private set

    lateinit var label: String

    val lazyValue: String by lazy { "computed" }

    var observed: Int = 0
        get() = field
        set(value) {
            field = value.coerceAtLeast(0)
        }
}

fun interface Callback {
    fun invoke(value: Int)
}

typealias Handler<T> = suspend (T) -> Unit

annotation class Marker(val names: Array<String> = [])

expect class Platform()

context(scope: Scope)
fun Scope.inContext() = Unit

private object Singleton
