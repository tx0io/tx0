use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_name, may_vary, one_line, operation, recovered, same_tokens};
use crate::types::{is_integral, type_of};

/// `a == a`, `x - x`, `done && done` and `count / count` have a result that does not depend on
/// the operand, or no effect at all: one side was meant to be something else. Operands with
/// calls, increments or assignments are left alone, since they may differ between the two
/// evaluations, and so are `==` and `!=` on operands that may be floating point, where they
/// test for NaN.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "both operands of a binary operator are the same expression",
        ))
    }
}

impl Default for IdenticalOperands {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const OPERATORS: [&str; 15] =
            ["==", "!=", "<", "<=", ">", ">=", "&&", "||", "-", "/", "%", "^", "&", "|", "??"];
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !OPERATORS.contains(&op.operator) || !same_tokens(op.left, op.right) {
                continue;
            }
            if may_vary(op.left) || !has_name(op.left) || recovered(expr) {
                continue;
            }
            if matches!(op.operator, "==" | "!=" | "<" | "<=" | ">" | ">=") && !surely_not_floating(op.left) {
                continue;
            }
            let shown = one_line(cx, op.left);
            cx.report(expr, format!("both operands of `{}` are `{shown}`", op.operator))
                .note("one side was probably meant to be another expression")
                .emit();
        }
    }
}

/// Whether an operand's type is known and cannot hold NaN: integral, `bool`, `char` or
/// `string`.
fn surely_not_floating(expr: SyntaxNode<'_>) -> bool {
    type_of(expr).is_some_and(|t| is_integral(&t) || matches!(t.as_str(), "bool" | "string" | "char"))
}
