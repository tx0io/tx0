use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::{bool_literal, macro_args, macro_name};

declare! {
    /// `assert!(true)` checks nothing, and `assert!(false)` always panics, which `panic!` or
    /// `unreachable!` say directly. Either way the assertion is not testing a condition.
    ConstantAssertion, "constant-assertion", Recommended, Warning, ["smell"],
    "an assertion's condition is the literal `true` or `false`"
}

impl ConstantAssertion {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            if name != "assert" && name != "debug_assert" {
                continue;
            }
            let Some(args) = macro_args(call) else { continue };
            let Some(value) = args.first().and_then(|a| bool_literal(*a)) else { continue };
            let message = if value {
                format!("`{name}!(true)` checks nothing")
            } else {
                format!("`{name}!(false)` always panics; `panic!` or `unreachable!` says so directly")
            };
            cx.report(call, message).emit();
        }
    }
}
