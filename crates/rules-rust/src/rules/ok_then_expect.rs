use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `result.ok().expect("msg")` turns the error into `None` first, so the panic message lacks
    /// the error. `result.expect("msg")` prints it.
    OkThenExpect, "ok-then-unwrap", Strict, Warning, ["style"],
    "`.ok().unwrap()` or `.ok().expect()` throws away the error that `unwrap` would show"
}

impl OkThenExpect {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("unwrap") || c.named("expect")) {
                continue;
            }
            let Some(inner) = MethodCall::of(c.receiver) else { continue };
            if inner.named("ok") && inner.arg_count() == 0 {
                let name = text(c.name);
                cx.report(call, format!("`.ok().{name}()` drops the error that `.{name}()` would print"))
                    .emit();
            }
        }
    }
}
