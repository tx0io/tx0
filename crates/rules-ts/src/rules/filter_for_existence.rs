use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR, INDEX_EXPR, MEMBER_EXPR};

use super::{calls, info};
use crate::syntax::{Constant, constant, operation, unparen};

/// `items.filter(isOpen).length > 0` builds a whole array to learn whether one element
/// matches, and `items.filter(isOpen)[0]` to take the first match; `items.some(isOpen)`
/// and `items.find(isOpen)` stop at the first match and say what is asked.
///
/// Reported are `.filter(...).length` compared with `0` by `>`, `!==`, `!=`, `===` or `==`,
/// or with `1` by `>=`, and `.filter(...)[0]`. There is no fix, since the receiver may be
/// an object other than an array.
pub(crate) struct FilterForExistence(RuleInfo);

impl FilterForExistence {
    pub(crate) fn new() -> Self {
        Self(info(
            "filter-for-existence",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an array is filtered whole only to test for a match or take the first one",
        ))
    }
}

impl Default for FilterForExistence {
    fn default() -> Self {
        Self::new()
    }
}

fn is_filter(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == CALL_EXPR && calls::name(node) == Some(b"filter") && calls::receiver(node).is_some()
}

impl Rule for FilterForExistence {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR, INDEX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for comparison in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(comparison) else { continue };
            let length = unparen(op.left);
            let filtered = length.kind() == MEMBER_EXPR
                && length.last_token().is_some_and(|t| t.text() == b"length")
                && length.first_child().is_some_and(is_filter);
            if !filtered {
                continue;
            }
            let Some(Constant::Number(n)) = constant(op.right) else { continue };
            let test = match op.operator {
                ">" | "!==" | "!=" | "===" | "==" => n.abs() < f64::EPSILON,
                ">=" => (n - 1.0).abs() < f64::EPSILON,
                _ => false,
            };
            if test {
                found.push((
                    comparison,
                    "this filters the whole array to test for a match; `some` stops at the first",
                ));
            }
        }
        for access in cx.nodes_of(INDEX_EXPR) {
            let Some(index) = access.children().nth(1) else { continue };
            if access.first_child().is_some_and(is_filter)
                && constant(index).is_some_and(|c| matches!(c, Constant::Number(n) if n.abs() < f64::EPSILON))
            {
                found.push((
                    access,
                    "this filters the whole array to take the first match; `find` stops there",
                ));
            }
        }
        found.sort_by_key(|(n, _)| n.id().0);
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
