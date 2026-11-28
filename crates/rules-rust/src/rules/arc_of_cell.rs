use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Arc` exists to share a value between threads, but `RefCell`, `Cell` and `Rc` are not
    /// `Sync`, so the `Arc` can never cross a thread. Either `Rc` is enough, or a `Mutex`,
    /// `RwLock` or atomic was meant.
    ArcOfCell, "arc-around-single-thread-cell", Recommended, Warning, ["bug", "concurrency"],
    "an `Arc` holds a `RefCell`, `Cell` or `Rc`, which cannot be shared between threads"
}

impl ArcOfCell {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if !c.path_ends_with(&["Arc", "new"]) {
                continue;
            }
            let Some(inner) = c.arguments().next().and_then(Call::of) else { continue };
            let Some(path) = inner.path() else { continue };
            let cell = ["RefCell", "Cell", "Rc"].into_iter().find(|t| ends_with(&path, &[t, "new"]));
            if let Some(cell) = cell {
                cx.report(call, format!("an `Arc<{cell}>` cannot be shared between threads"))
                    .note("use `Rc` for one thread, or a `Mutex`, `RwLock` or atomic for several")
                    .emit();
            }
        }
    }
}
