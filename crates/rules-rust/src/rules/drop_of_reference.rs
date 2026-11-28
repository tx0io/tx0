use tx0_rule::Context;
use tx0_rust::kind::{CALL_EXPR, MUT_KW, REF_EXPR};

use crate::syntax::one_line_cut;
use crate::syntax::{Call, unparen};

declare! {
    /// `drop(&x)` drops the reference, not `x`: a reference has no destructor, so nothing
    /// happens, and `x` lives on, with its lock or file still held. `mem::forget(&x)` is
    /// pointless in the same way. The call was meant to take `x` by value.
    DropOfReference, "drop-of-reference", Default, Warning, ["bug"],
    "`drop` or `mem::forget` is called with a reference, which does nothing"
}

impl DropOfReference {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            let name = if path == "drop" || path.ends_with("mem::drop") {
                "drop"
            } else if path.ends_with("mem::forget") {
                "forget"
            } else {
                continue;
            };
            let args: Vec<_> = c.arguments().collect();
            let [arg] = args.as_slice() else { continue };
            let arg = unparen(*arg);
            if arg.kind() == REF_EXPR && arg.child_token(MUT_KW).is_none() {
                let Some(inner) = arg.first_child() else { continue };
                let text = one_line_cut(cx, inner);
                cx.report(call, format!("`{name}` gets a reference, so `{text}` itself is not affected"))
                    .emit();
            }
        }
    }
}
