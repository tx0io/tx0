use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{AMP2, BINARY_EXPR, NAME_REF, PIPE2};
use tx0_syntax::SyntaxNode;

use crate::syntax::{operation, unparen};

/// In `x > 5 && x > 3` the second test is always true when the first is; in
/// `x < 3 || x < 5` the first adds nothing. Usually one bound was meant to be the other way
/// round.
///
/// Reported is `&&` or `||` of two comparisons of the same simple name with integer
/// literals, pointing the same way, where one implies the other.
pub(crate) struct RedundantRangeCheck(RuleInfo);

impl RedundantRangeCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "overlapping-bounds",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "two comparisons of the same variable with constants are joined so that one of them decides alone, as in `x > 5 && x > 3`",
        ))
    }
}

impl Default for RedundantRangeCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantRangeCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let and = expr.child_token(AMP2).is_some();
            if !and && expr.child_token(PIPE2).is_none() {
                continue;
            }
            let Some(op) = operation(expr) else { continue };
            let (Some(a), Some(b)) = (bound(op.left), bound(op.right)) else { continue };
            if a.0 != b.0 || a.1 != b.1 {
                continue;
            }
            if a.2 != b.2 {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "one of these comparisons decides alone").emit();
        }
    }
}

/// A comparison of a name with a literal, as the name, whether it tests for greater values,
/// and the bound normalized to a strict comparison.
fn bound(expr: SyntaxNode<'_>) -> Option<(&[u8], bool, i64)> {
    let op = operation(unparen(expr))?;
    let (left, right) = (unparen(op.left), unparen(op.right));
    let (name, value, operator) = if left.kind() == NAME_REF {
        (left.text(), super::facts::int_value(right)?, op.operator.to_owned())
    } else if right.kind() == NAME_REF {
        let flipped = match op.operator {
            "<" => ">",
            ">" => "<",
            "<=" => ">=",
            ">=" => "<=",
            _ => return None,
        };
        (right.text(), super::facts::int_value(left)?, flipped.to_owned())
    } else {
        return None;
    };
    match operator.as_str() {
        ">" => Some((name, true, value)),
        ">=" => Some((name, true, value.checked_sub(1)?)),
        "<" => Some((name, false, value)),
        "<=" => Some((name, false, value.checked_add(1)?)),
        _ => None,
    }
}
