use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR};

use super::info;
use crate::syntax::{Constant, callee, constant, member, operation, same_tokens, unparen};

/// `some` returns `false` for an empty array without calling its callback, so
/// `list.length > 0 && list.some(f)` is the same as `list.some(f)`.
///
/// Reported are `&&` expressions whose left side tests the `length` of an array for being
/// non-zero and whose right side calls `some` on the same array.
pub(crate) struct LengthGuardBeforeSome(RuleInfo);

impl LengthGuardBeforeSome {
    pub(crate) fn new() -> Self {
        Self(info(
            "length-guard-before-some",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an array's length is checked before `some`, which already gives `false` for an empty array",
        ))
    }
}

impl Default for LengthGuardBeforeSome {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LengthGuardBeforeSome {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".some(") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "&&") else { continue };
            let right = unparen(op.right);
            let Some((array, "some")) = callee(right).filter(|_| right.kind() == CALL_EXPR).and_then(member)
            else {
                continue;
            };
            let left = unparen(op.left);
            let length = |n: tx0_syntax::SyntaxNode<'_>| {
                member(n).is_some_and(|(o, name)| name == "length" && same_tokens(o, array))
            };
            let guard = length(left)
                || operation(left).is_some_and(|o| {
                    length(o.left)
                        && matches!(o.operator, ">" | "!==" | "!=")
                        && constant(o.right) == Some(Constant::Number(0.0))
                });
            if guard {
                cx.report(op.left, "`some` gives `false` for an empty array, so this check is not needed")
                    .emit();
            }
        }
    }
}
