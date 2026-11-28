use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// When `assert!(result.is_ok())` fails, the message says only that the expression was false.
    /// `result.unwrap()` or `result.expect(..)` panics with the error itself.
    AssertIsOk, "assert-is-ok", Strict, Warning, ["test"],
    "`assert!(x.is_ok())` fails without showing the error, which `x.unwrap()` would print"
}

impl AssertIsOk {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            if macro_name(call) != Some("assert") {
                continue;
            }
            let Some(args) = macro_args(call) else { continue };
            let Some(first) = args.first().and_then(|a| MethodCall::of(*a)) else { continue };
            if (first.named("is_ok") || first.named("is_some")) && first.arg_count() == 0 {
                let method = text(first.name);
                cx.report(
                    call,
                    format!("a failed `{method}()` assertion hides the value; `unwrap()` shows it"),
                )
                .emit();
            }
        }
    }
}
