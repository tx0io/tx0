use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{bool_value, one_line, operation};

use super::info;

/// `x && true` is `x`, and `x || false` is `x`; `x && false` is always false and `x || true`
/// always true, so the other operand stops mattering. Such literals are often left over from
/// debugging, where a branch was switched off by hand and then forgotten.
pub(crate) struct BoolLiteralOperand(RuleInfo);

impl BoolLiteralOperand {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-literal-operand",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`true` or `false` is an operand of `&&` or `||`, so the condition is fixed or the literal does nothing",
        ))
    }
}

impl Default for BoolLiteralOperand {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoolLiteralOperand {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["true", "false"]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let and = match op.operator {
                "&&" => true,
                "||" => false,
                _ => continue,
            };
            let Some(value) = bool_value(op.right).or_else(|| bool_value(op.left)) else { continue };
            let shown = one_line(cx, expr);
            let effect = if value == and { "does nothing" } else { "fixes the result" };
            cx.report(expr, format!("the literal in `{shown}` {effect}")).emit();
        }
    }
}
