use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, EXPR_STMT};

use super::info;
use crate::syntax::{callee, member, same_tokens, unparen};

/// `push` accepts any number of elements. Consecutive calls on the same array, each with
/// one value, can be combined into one call that shows the values together.
///
/// Reported are `push` statements that directly follow a `push` statement on the same
/// array.
pub(crate) struct ConsecutivePushCalls(RuleInfo);

impl ConsecutivePushCalls {
    pub(crate) fn new() -> Self {
        Self(info(
            "consecutive-push-calls",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "several `push` calls in a row add to the same array, where one call takes all the values",
        ))
    }
}

impl Default for ConsecutivePushCalls {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConsecutivePushCalls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        fn push_target(stmt: tx0_syntax::SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxNode<'_>> {
            let call = unparen(stmt.first_child()?);
            if call.kind() != CALL_EXPR {
                return None;
            }
            let (object, name) = callee(call).and_then(member)?;
            (name == "push").then_some(object)
        }
        if !cx.text().contains(".push(") {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(object) = push_target(stmt) else { continue };
            let Some(previous) = crate::syntax::previous_sibling(stmt).filter(|p| p.kind() == EXPR_STMT)
            else {
                continue;
            };
            if push_target(previous).is_some_and(|o| same_tokens(o, object))
                && !crate::syntax::may_vary(object)
            {
                cx.report(stmt, "this `push` could be combined with the one before").emit();
            }
        }
    }
}
