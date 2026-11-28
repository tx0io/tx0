use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `is_ascii_digit()` names the check that `is_digit(10)` and `to_digit(10).is_some()`
    /// perform.
    DigitRadixTen, "is-digit-radix-ten", Strict, Warning, ["style"],
    "`c.is_digit(10)` checks for an ASCII digit, which `is_ascii_digit()` says by name"
}

impl DigitRadixTen {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if c.named("is_digit") && c.arguments().next().and_then(int_value) == Some(10) {
                cx.report(call, "`is_ascii_digit()` says this by name").emit();
            }
        }
    }
}
