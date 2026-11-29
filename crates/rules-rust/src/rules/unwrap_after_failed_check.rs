use tx0_rule::Context;
use tx0_rust::kind::{BANG, BLOCK, IF_EXPR, METHOD_CALL_EXPR, PREFIX_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::{MethodCall, may_vary, same_tokens, unparen};

declare! {
    /// `if x.is_none() { x.unwrap() }` panics every time the branch runs: the condition has
    /// just established that there is nothing to unwrap. The same holds for `is_err` with
    /// `unwrap` and for `is_ok` with `unwrap_err`. The condition or the branch is inverted.
    UnwrapAfterFailedCheck, "unwrap-after-failed-check", Default, Error, ["bug"],
    "a value is unwrapped in the branch where it was found to be empty or an error"
}

/// The receiver and the method that would certainly panic in the branch, for a condition
/// like `x.is_none()` or `!x.is_some()`.
fn failing_check(condition: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &'static [&'static str])> {
    let condition = unparen(condition);
    let (call, negated) =
        if condition.kind() == PREFIX_EXPR && condition.first_token().is_some_and(|t| t.kind() == BANG) {
            (MethodCall::of(unparen(condition.first_child()?))?, true)
        } else {
            (MethodCall::of(condition)?, false)
        };
    if call.arg_count() != 0 || may_vary(call.receiver) {
        return None;
    }
    let name = std::str::from_utf8(call.name.text()).ok()?;
    let panics: &'static [&'static str] = match (name, negated) {
        ("is_none" | "is_err", false) | ("is_some" | "is_ok", true) => &["unwrap", "expect"],
        ("is_ok", false) | ("is_err", true) => &["unwrap_err", "expect_err"],
        _ => return None,
    };
    Some((call.receiver, panics))
}

impl UnwrapAfterFailedCheck {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(IF_EXPR) {
            let Some(condition) = expr.first_child() else { continue };
            let Some((receiver, panics)) = failing_check(condition) else { continue };
            let Some(then) = expr.children().nth(1).filter(|b| b.kind() == BLOCK) else { continue };
            let found = then.descendants().filter(|d| d.kind() == METHOD_CALL_EXPR).find(|d| {
                MethodCall::of(*d).is_some_and(|c| {
                    panics.iter().any(|p| c.named(p)) && same_tokens(unparen(c.receiver), unparen(receiver))
                })
            });
            if let Some(call) = found {
                let text = one_line_cut(cx, receiver);
                cx.report(
                    call,
                    format!("this always panics: the condition found `{text}` empty or an error"),
                )
                .label(condition, "checked here")
                .emit();
            }
        }
    }
}
