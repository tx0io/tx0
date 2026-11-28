use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, ELEMENT_ACCESS, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{may_vary, one_line, operation, plain_path, same_tokens, unparen};

/// `x == null && x.Length > 0` dereferences `x` exactly when it is null, and `x != null ||
/// x.Length > 0` does the same: the operator, or the comparison, was meant the other way.
pub(crate) struct NullCheckWrongOperator(RuleInfo);

impl NullCheckWrongOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-check-wrong-operator",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is used on the side of `&&` or `||` where it is known to be null",
        ))
    }
}

impl Default for NullCheckWrongOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullCheckWrongOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let wanted = match op.operator {
                "&&" => "==",
                "||" => "!=",
                _ => continue,
            };
            let left = unparen(op.left);
            let Some(test) = operation(left).filter(|t| t.operator == wanted) else { continue };
            let tested = if test.right.text() == b"null" {
                test.left
            } else if test.left.text() == b"null" {
                test.right
            } else {
                continue;
            };
            if !plain_path(tested) || may_vary(tested) {
                continue;
            }
            let deref = op.right.descendants().find(|n| {
                (n.kind() == MEMBER_ACCESS || n.kind() == ELEMENT_ACCESS)
                    && n.first_child().is_some_and(|r| same_tokens(unparen(r), tested))
            });
            if let Some(deref) = deref {
                let shown = one_line(cx, tested);
                cx.report(deref, format!("`{shown}` is used here where it is null"))
                    .label(left, "it is known to be null on this side")
                    .emit();
            }
        }
    }
}
