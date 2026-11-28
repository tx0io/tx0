use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{BINARY_EXPR, PAREN_EXPR, PREFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::syntax::{negates, operation};

/// `!(a == b)` says `a != b` in a roundabout way, and `!(a != b)` says `a == b`. The fix
/// writes the comparison the other way round.
///
/// Only `==` and `!=` are reported: `!(a < b)` differs from `a >= b` when either side is a
/// floating-point NaN.
pub(crate) struct NegatedEquality(RuleInfo);

impl NegatedEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-of-equality",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "an equality comparison is negated with `!` instead of using the opposite operator",
        ))
    }
}

impl Default for NegatedEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PREFIX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if !negates(expr) {
                continue;
            }
            let Some(paren) = expr.first_child().filter(|c| c.kind() == PAREN_EXPR) else { continue };
            let Some(inner) = paren.first_child().filter(|c| c.kind() == BINARY_EXPR) else { continue };
            let Some(op) = operation(inner) else { continue };
            let opposite = match op.operator {
                "==" => "!=",
                "!=" => "==",
                _ => continue,
            };
            let left = cx.text_of(op.left).to_owned();
            let right = cx.text_of(op.right).to_owned();
            found.push((expr, format!("{left} {opposite} {right}"), op.operator));
        }
        for (expr, replacement, operator) in found {
            let opposite = if operator == "==" { "!=" } else { "==" };
            cx.report(expr, format!("`!(... {operator} ...)` can be written with `{opposite}`"))
                .fix(Applicability::Safe, format!("use `{opposite}`"), vec![replace(expr, replacement)])
                .emit();
        }
    }
}
