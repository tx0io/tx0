use tx0_rule::Context;
use tx0_rust::kind::METHOD_CALL_EXPR;

use crate::syntax::{MethodCall, int_value};

declare! {
    /// `iter.step_by(0)` panics: a step of zero would never advance.
    StepByZero, "step-by-zero", Default, Error, ["bug"],
    "`step_by(0)` is called, which panics"
}

impl StepByZero {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if c.named("step_by") && c.arg_count() == 1 && c.arguments().next().and_then(int_value) == Some(0)
            {
                cx.report(call, "`step_by(0)` panics").emit();
            }
        }
    }
}
