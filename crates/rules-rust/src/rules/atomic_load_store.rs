use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::one_line_cut;
use crate::syntax::*;

declare! {
    /// `counter.store(counter.load(o) + 1, o)` reads and writes in two steps; an update by
    /// another thread between them is overwritten. `fetch_add`, `fetch_update` or
    /// `compare_exchange` do it atomically.
    AtomicLoadStore, "atomic-load-then-store", Recommended, Warning, ["bug", "concurrency"],
    "an atomic is stored with a value computed from its own `load`, which loses updates made in between"
}

impl AtomicLoadStore {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("store") || c.arg_count() != 2 {
                continue;
            }
            let Some(value) = c.arguments().next() else { continue };
            let reads_itself = std::iter::once(value)
                .chain(value.descendants())
                .filter_map(MethodCall::of)
                .any(|m| m.named("load") && same_tokens(m.receiver, c.receiver));
            if reads_itself {
                cx.report(
                    call,
                    format!("`{}` is loaded and stored in two steps", one_line_cut(cx, c.receiver)),
                )
                .note("use `fetch_add`, `fetch_update` or `compare_exchange`")
                .emit();
            }
        }
    }
}
