use tx0_rule::Context;
use tx0_rust::kind::CALL_EXPR;

use crate::syntax::Call;

declare! {
    /// `mem::transmute` reinterprets the bits of one type as another, with no check that the
    /// result is a valid value of the target type. Most uses have safe replacements:
    /// `from_bits`, `to_ne_bytes`, `from_ne_bytes`, pointer casts or `bytemuck`-style APIs.
    /// This lists every call, for review.
    TransmuteCall, "transmute-call", Strict, Note, ["security"],
    "`mem::transmute` is called"
}

impl TransmuteCall {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if c.path_ends_with(&["transmute"]) || c.path_ends_with(&["transmute_copy"]) {
                cx.report(call, "`transmute` reinterprets bits without checking the result").emit();
            }
        }
    }
}
