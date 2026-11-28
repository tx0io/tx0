use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::one_line_cut;
use crate::syntax::{macro_args, macro_name, may_vary, same_tokens};

declare! {
    /// `assert_eq!(x, x)` always passes and `assert_ne!(x, x)` always fails: both sides are
    /// the same expression. One of them was meant to be the expected value.
    AssertSameArguments, "assert-same-arguments", Default, Warning, ["bug"],
    "`assert_eq!` or `assert_ne!` compares an expression with itself"
}

impl AssertSameArguments {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            if !matches!(name, "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne") {
                continue;
            }
            let Some(args) = macro_args(call) else { continue };
            let [left, right, ..] = args.as_slice() else { continue };
            if same_tokens(*left, *right) && !may_vary(*left) {
                let text = one_line_cut(cx, *left);
                cx.report(call, format!("both arguments of `{name}!` are `{text}`")).emit();
            }
        }
    }
}
