use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee, member, same_tokens};

/// `node.remove()` detaches a node from its parent in one call and does nothing when it
/// has none, where the long form throws on a node without a parent.
///
/// Reported are calls `x.parentNode.removeChild(x)` and `x.parentElement.removeChild(x)`
/// where both `x` are the same expression.
pub(crate) struct RemoveThroughParent(RuleInfo);

impl RemoveThroughParent {
    pub(crate) fn new() -> Self {
        Self(info(
            "remove-through-parent",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a node is removed with `node.parentNode.removeChild(node)` where `node.remove()` does it",
        ))
    }
}

impl Default for RemoveThroughParent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemoveThroughParent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("removeChild") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((parent, "removeChild")) = callee(call).and_then(member) else { continue };
            let Some((node, "parentNode" | "parentElement")) = member(parent) else { continue };
            let args = arguments(call);
            if args.len() == 1 && same_tokens(args[0], node) {
                cx.report(call, "`remove()` detaches the node without going through its parent").emit();
            }
        }
    }
}
