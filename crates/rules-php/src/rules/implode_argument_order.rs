use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ARRAY_EXPR, INTERPOLATED_STRING, LITERAL, STRING};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, calls, unparen};

/// `implode($parts, ', ')`: the separator comes first. The reversed order was accepted for
/// a long time and was removed in PHP 8, where the call fails.
pub(crate) struct ImplodeArgumentOrder(RuleInfo);

impl ImplodeArgumentOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "implode-argument-order",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`implode` gets the array first and the separator second",
        ))
    }
}

fn is_string(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == INTERPOLATED_STRING
        || node.kind() == LITERAL && node.first_token().is_some_and(|t| t.kind() == STRING)
}

impl Rule for ImplodeArgumentOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> =
            calls(cx).filter(|c| matches!(c.name(), "implode" | "join") && c.arg_count() == 2).collect();
        for call in found {
            let (Some(first), Some(second)) = (call.arg(0), call.arg(1)) else { continue };
            let array_first = unparen(first).kind() == ARRAY_EXPR || !is_string(first);
            if !(is_string(second) && array_first) {
                continue;
            }
            let name = call.name().to_owned();
            cx.report(call.node, format!("`{name}` gets the separator as its second argument"))
                .note("PHP 8 accepts only the separator first; swap the arguments")
                .emit();
        }
    }
}
