use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `let p = vec![1, 2, 3].as_ptr();` takes a pointer into a vector that is freed as soon as
    /// the `let` ends, so `p` dangles from the start. The value has to live in a variable for as
    /// long as the pointer is used.
    PointerToTemporary, "pointer-to-temporary", Default, Error, ["bug", "unsafe"],
    "a raw pointer is taken from a temporary value that is dropped at the end of the statement"
}

impl PointerToTemporary {
    fn run(cx: &mut Context<'_>) {
        for statement in cx.nodes_of(LET_STMT) {
            let Some(value) = statement.children().last() else { continue };
            let Some(call) = MethodCall::of(value) else { continue };
            if !(call.named("as_ptr") || call.named("as_mut_ptr")) {
                continue;
            }
            let receiver = call.receiver;
            let temporary = match receiver.kind() {
                MACRO_CALL => matches!(macro_name(receiver), Some("vec" | "format")),
                CALL_EXPR => Call::of(receiver).and_then(|c| c.path()).is_some_and(|p| {
                    ["String::from", "Vec::from", "String::new", "Vec::new"].iter().any(|t| p.ends_with(t))
                }),
                METHOD_CALL_EXPR => MethodCall::of(receiver).is_some_and(|m| {
                    ["to_vec", "to_string", "to_owned", "into_bytes"].iter().any(|n| m.named(n))
                }),
                _ => false,
            };
            if temporary {
                cx.report(
                    value,
                    "the pointer points into a temporary that is dropped at the end of this statement",
                )
                .note("keep the value in a variable while the pointer is used")
                .emit();
            }
        }
    }
}
