use tx0_kotlin_rules::lower::{Declared, Lowered};

const FILE: &str = r#"
package app.routes

import io.ktor.server.application.*

data class User(val id: String, val name: String?) {
    companion object {
        fun of(id: String): User = User(id, null)
    }

    val label: String
        get() = name ?: id
}

class UserRoutes(private val repo: Repo) {
    private var cache: User? = null

    suspend fun show(call: ApplicationCall, id: String?): String {
        requireNotNull(id)
        val user = repo.find(id) ?: return "missing"
        val name = user.name?.trim()?.lowercase() ?: "anonymous"
        for ((i, line) in listOf("a", "b").withIndex()) {
            if (line.isNullOrEmpty()) continue
            cache = user
        }
        val kind = when (val c = cache) {
            null -> "none"
            is User -> c.label
            else -> "other"
        }
        return try {
            name + kind + user.label!!.length
        } catch (e: IllegalStateException) {
            e.message ?: "error"
        } finally {
            cache = null
        }
    }

    fun String.shout(): String = this.uppercase()
}

fun main() {
    val r = System.getenv("PORT")?.toInt() ?: 8080
    println(r)
}
"#;

#[test]
fn every_body_verifies_and_signatures_are_read() {
    let tree = tx0_kotlin::parse(FILE.as_bytes());
    let lowered = Lowered::new(&tree);
    let paths: Vec<&str> = lowered.bodies.iter().map(|b| b.path.as_str()).collect();
    assert_eq!(paths, ["User.of", "User.label.get", "UserRoutes.show", "UserRoutes.shout", "main"]);
    for b in &lowered.bodies {
        tx0_ir::verify(&b.body).unwrap_or_else(|e| panic!("{}: {e:?}", b.path));
        assert_eq!(b.body.func.package.as_ref(), "app.routes");
    }
    let show = &lowered.bodies[2].signature;
    assert_eq!(show.params, [Declared::NonNull, Declared::Nullable]);
    assert_eq!(show.ret, Declared::NonNull);
}

#[test]
fn safe_calls_do_not_dereference_on_the_null_side() {
    let tree = tx0_kotlin::parse(b"fun f(d: D?): Int = d?.x ?: 0");
    let lowered = Lowered::new(&tree);
    let dump = lowered.bodies[0].body.dump();
    assert!(dump.contains("eq"), "{dump}");
    assert_eq!(dump.matches("load").count(), 1, "{dump}");
}

#[test]
fn any_prefix_of_a_file_lowers_without_panicking() {
    let bytes = FILE.as_bytes();
    for end in (0..bytes.len()).step_by(5) {
        let tree = tx0_kotlin::parse(&bytes[..end]);
        for b in Lowered::new(&tree).bodies {
            tx0_ir::verify(&b.body).unwrap_or_else(|e| panic!("prefix {end}, {}: {e:?}", b.path));
        }
    }
}
