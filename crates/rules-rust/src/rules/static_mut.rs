use tx0_rule::Context;
use tx0_rust::kind::{MUT_KW, NAME, STATIC};

use crate::syntax::item_name;

declare! {
    /// A `static mut` can be read and written from any thread without synchronisation, and
    /// every access is `unsafe` with no help from the compiler; references to it are easy to
    /// make unsound and are denied by default in Rust 2024. An atomic, a `Mutex`, a
    /// `OnceLock` or a `thread_local!` does the same job safely.
    StaticMut, "static-mut", Recommended, Warning, ["security", "concurrency"],
    "a `static mut` is declared"
}

impl StaticMut {
    fn run(cx: &mut Context<'_>) {
        for item in cx.nodes_of(STATIC) {
            if item.child_token(MUT_KW).is_some() {
                let name = item_name(item).unwrap_or("this static").to_owned();
                cx.report(
                    item.child(NAME).unwrap_or(item),
                    format!("`{name}` is a `static mut`, which any thread can change unsynchronized"),
                )
                .note("use an atomic, a `Mutex`, a `OnceLock` or `thread_local!`")
                .emit();
            }
        }
    }
}
