mod common;

use common::example;

#[test]
fn platform_types_from_java() {
    example(
        "null-dereference-across-calls",
        r#"
package app

import java.io.BufferedReader
import java.io.File

fun home(): String {
    return System.getProperty("app.home").trim() // want "`System.getProperty(...)` can return `null`"
}

fun homeSafe(): String {
    return System.getProperty("app.home")?.trim() ?: "/"
}

fun homeChecked(): String {
    val home = System.getProperty("app.home")
    if (home == null) {
        return "/"
    }
    return home.trim()
}

fun homeDeclared(): String {
    val home: String = System.getProperty("app.home")
    return home.trim()
}

fun homeAsserted(): Int {
    return System.getenv("HOME")!!.length
}

fun firstLine(reader: BufferedReader): Int {
    val line = reader.readLine()
    return line.length // want "`readLine(...)` can return `null`"
}

fun firstLineWhen(reader: BufferedReader): Int {
    val line = reader.readLine()
    return when {
        line.isNullOrEmpty() -> 0
        else -> line.length
    }
}

fun files(dir: File): Int {
    return dir.listFiles().size // want "`listFiles(...)` can return `null`"
}

fun env() = System.getenv("APP_ENV")

fun envUpper(): String {
    return env().uppercase() // want "`env(...)` can return `null`"
}
"#,
    );
}

#[test]
fn functions_of_the_file() {
    example(
        "null-dereference-across-calls",
        r"
package app

class Repo(private val items: Map<String, String>) {
    fun size(text: String?): Int {
        return text!!.length
    }

    fun caller(): Int {
        return size(null)
    }

    fun length(text: String): Int {
        return text.length
    }
}
",
    );
}

#[test]
fn declared_types_and_defined_properties() {
    example(
        "null-dereference-across-calls",
        r#"
package app

class Ranges(private val ranges: List<LongRange>) {
    fun single(length: Long): LongRange? {
        if (ranges.isEmpty()) {
            return null
        }
        return 0L..length
    }

    fun merge(length: Long): List<LongRange> {
        return single(length).toList()
    }

    private fun <T> T?.toList(): List<T> = if (this == null) emptyList() else listOf(this)
}

fun platform(): String {
    return System.getProperty("os.name").lowercase()
}
"#,
    );
}

#[test]
fn servlet_methods_only_on_requests() {
    example(
        "null-dereference-across-calls",
        r#"
import javax.servlet.http.HttpServletRequest

interface Part {
    fun getHeader(name: String): Array<String>
}

fun encoding(part: Part): String {
    return part.getHeader("Content-Transfer-Encoding")[0]
}

fun agent(request: HttpServletRequest): Int {
    return request.getHeader("User-Agent").length // want "`getHeader(...)` can return `null`"
}
"#,
    );
}
