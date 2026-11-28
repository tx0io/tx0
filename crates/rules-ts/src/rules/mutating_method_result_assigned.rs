use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ASSIGN_EXPR, CALL_EXPR, DECLARATOR, MEMBER_EXPR, NAME_REF, THIS_EXPR};

use super::info;
use crate::syntax::{callee, member, unparen};

/// `sort` and `reverse` reorder the array they are called on and return that same array.
/// `const sorted = list.sort()` therefore also reorders `list`, which code reading it
/// later does not expect. `toSorted` and `toReversed`, or a copy first, leave it alone.
///
/// Reported are `sort` and `reverse` calls on a name or property whose result initializes
/// a variable or is assigned, unless the array was copied in the same expression.
pub(crate) struct MutatingMethodResultAssigned(RuleInfo);

impl MutatingMethodResultAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutating-method-result-assigned",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of `sort` or `reverse` is stored as if it were a new array, but the original array is changed too",
        ))
    }
}

impl Default for MutatingMethodResultAssigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutatingMethodResultAssigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".sort(") && !cx.text().contains(".reverse(") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, method @ ("sort" | "reverse"))) = callee(call).and_then(member) else {
                continue;
            };
            let object = unparen(object);
            if !matches!(object.kind(), k if k == NAME_REF || k == MEMBER_EXPR || k == THIS_EXPR) {
                continue;
            }
            let mut node = call;
            while let Some(parent) = node.parent().filter(|p| p.kind() == tx0_ts::kind::PAREN_EXPR) {
                node = parent;
            }
            let back = node
                .parent()
                .filter(|p| p.kind() == ASSIGN_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .is_some_and(|target| crate::syntax::same_tokens(unparen(target), object));
            let stored = !back
                && node.parent().is_some_and(|p| {
                    (p.kind() == DECLARATOR && p.children().last() == Some(node))
                        || (p.kind() == ASSIGN_EXPR && p.children().last() == Some(node))
                });
            if stored {
                cx.report(call, format!("`{method}` changes this array in place and returns it, not a copy"))
                    .emit();
            }
        }
    }
}
