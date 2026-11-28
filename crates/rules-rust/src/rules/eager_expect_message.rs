use tx0_rule::Context;
use tx0_rust::kind::{MACRO_CALL, METHOD_CALL_EXPR, REF_EXPR};

use crate::syntax::{MethodCall, macro_name, unparen};

declare! {
    /// `.expect(&format!("no {}", key))` builds the message on every call, also when the
    /// value is there and the message is thrown away. `unwrap_or_else(|| panic!("no {key}"))`
    /// builds it only on failure.
    EagerExpectMessage, "eager-expect-message", Strict, Note, ["performance"],
    "the message of `expect` is formatted even when it is not needed"
}

impl EagerExpectMessage {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("expect") || c.arg_count() != 1 {
                continue;
            }
            let Some(mut arg) = c.arguments().next() else { continue };
            arg = unparen(arg);
            if arg.kind() == REF_EXPR {
                let Some(inner) = arg.first_child() else { continue };
                arg = inner;
            }
            if arg.kind() == MACRO_CALL && macro_name(arg) == Some("format") {
                cx.report(arg, "this message is formatted even when `expect` succeeds")
                    .note("use `unwrap_or_else(|| panic!(...))`")
                    .emit();
            }
        }
    }
}
