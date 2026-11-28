use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{may_vary, operation, recovered, same_tokens, unparen};
use crate::types::{Type, type_of};

/// `x != x` is true only when `x` is NaN, which is a correct but cryptic way to say
/// `Double.isNaN(x)`; readers take it for a mistake.
///
/// Only operands whose declared type is the primitive `double` or `float` are reported;
/// for the boxes, `==` compares references. The fix calls `Double.isNaN` or
/// `Float.isNaN`, which gives the same result.
pub(crate) struct NanCheck(RuleInfo);

impl NanCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "nan-check",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a number is compared with itself to test for NaN",
        ))
    }
}

impl Default for NanCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NanCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (left, right) = (unparen(op.left), unparen(op.right));
            if !same_tokens(left, right) || may_vary(left) || recovered(expr) {
                continue;
            }
            let class = match type_of(&scopes, left) {
                Some(Type::Double) => "Double",
                Some(Type::Float) => "Float",
                _ => continue,
            };
            let operand = cx.text_of(left);
            let negation = if op.operator == "==" { "!" } else { "" };
            let replacement = format!("{negation}{class}.isNaN({operand})");
            let message = if op.operator == "==" {
                format!("`{operand} == {operand}` tests that `{operand}` is not NaN")
            } else {
                format!("`{operand} != {operand}` tests whether `{operand}` is NaN")
            };
            cx.report(expr, message)
                .fix(Applicability::Safe, format!("use `{class}.isNaN`"), vec![replace(expr, replacement)])
                .emit();
        }
    }
}
