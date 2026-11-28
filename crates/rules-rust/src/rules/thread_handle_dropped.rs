use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `thread::spawn(..)` and `tokio::spawn(..)` as statements detach the work: nothing waits for
    /// it at shutdown, and a panic inside it disappears. Keeping the handle and joining it, or
    /// a task set, keeps track of the work.
    ThreadHandleDropped, "spawned-thread-detached", Strict, Warning, ["concurrency"],
    "a thread or task is spawned and its handle dropped, so its result and panics are never seen"
}

impl ThreadHandleDropped {
    fn run(cx: &mut Context<'_>) {
        for statement in cx.nodes_of(EXPR_STMT) {
            let Some(c) = statement.first_child().and_then(Call::of) else { continue };
            let Some(path) = c.path() else { continue };
            if ends_with(&path, &["thread", "spawn"])
                || ends_with(&path, &["tokio", "spawn"])
                || ends_with(&path, &["task", "spawn"])
            {
                cx.report(c.callee, format!("the handle of `{path}` is dropped, so the work is detached"))
                    .emit();
            }
        }
    }
}
