use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{EXPR_STMT, FOR_UPDATE, LAMBDA_EXPR, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR};

/// `items[i++] = x` and `total = count-- * 2` change a variable and use it in one step.
/// The reader has to remember whether the value before or after the change is used, and
/// moving the expression changes the result.
///
/// Reported is `++` or `--` whose value is used: anywhere but as a statement of its own, in
/// the update of a `for` loop or as the body of a lambda.
pub(crate) struct IncrementInExpression(RuleInfo);

impl IncrementInExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "increment-in-expression",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an increment or decrement is used inside a larger expression, so the reader has to work out whether the old or the new value is used",
        ))
    }
}

impl Default for IncrementInExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncrementInExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [PREFIX_EXPR, POSTFIX_EXPR] {
            for expr in cx.nodes_of(kind) {
                if !expr.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2) {
                    continue;
                }
                let Some(parent) = expr.parent() else { continue };
                if [EXPR_STMT, FOR_UPDATE, LAMBDA_EXPR].contains(&parent.kind()) {
                    continue;
                }
                found.push(expr);
            }
        }
        found.sort_by_key(|n| n.id());
        for expr in found {
            cx.report(expr, "this increment or decrement is part of a larger expression").emit();
        }
    }
}
