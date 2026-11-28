use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `extend_from_slice` reserves the space and copies in one go, using a bulk copy for `Copy`
    /// types.
    ExtendCloned, "extend-from-cloned-iter", Strict, Warning, ["performance"],
    "`v.extend(s.iter().cloned())` copies a slice element by element where `extend_from_slice` copies it at once"
}

impl ExtendCloned {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("extend") || c.arg_count() != 1 {
                continue;
            }
            let Some(cloned) = c.arguments().next().and_then(MethodCall::of) else { continue };
            let Some(iter) = MethodCall::of(cloned.receiver) else { continue };
            if (cloned.named("cloned") || cloned.named("copied"))
                && iter.named("iter")
                && iter.arg_count() == 0
            {
                cx.report(call, "`extend_from_slice` copies the slice at once").emit();
            }
        }
    }
}
