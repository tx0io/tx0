use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::BINARY_EXPR;

use super::info;
use crate::syntax::{Constant, constant, operation, recovered};

/// `if (done === true)`, `visible == false`: comparing with a boolean literal says the
/// same as the value itself or its negation, in more words. With `==`, it also converts:
/// `"1" == true` holds.
///
/// Comparisons with `===` or `!==` are a way in TypeScript to tell `true` from other
/// values of a union, as `undefined`, which is why the rule is strict.
pub(crate) struct BoolLiteralComparison(RuleInfo);

impl BoolLiteralComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-literal-comparison",
            Tier::All,
            Level::Warning,
            &["style"],
            "an expression is tested against `true` or `false` with an equality operator",
        ))
    }
}

impl Default for BoolLiteralComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoolLiteralComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| matches!(o.operator, "==" | "===" | "!=" | "!=="))
            else {
                continue;
            };
            let literal = [op.left, op.right].into_iter().find_map(|e| match constant(e) {
                Some(Constant::Bool(b)) => Some(b),
                _ => None,
            });
            let both = matches!(constant(op.left), Some(Constant::Bool(_)))
                && matches!(constant(op.right), Some(Constant::Bool(_)));
            let Some(value) = literal.filter(|_| !both) else { continue };
            if recovered(expr) {
                continue;
            }
            cx.report(expr, format!("comparing with `{value}` restates the value; test it directly")).emit();
        }
    }
}
