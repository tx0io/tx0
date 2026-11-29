use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{may_vary, operation, recovered, same_tokens_any_case, snippet};

/// `$a == $a`, `$x && $x`, `$n - $n`: an operator with the same operand on both sides
/// gives a fixed result or just the operand, and the code usually meant two different
/// things, as `$a == $b`. Operands that call something, assign or increment are left
/// alone, since they can differ between the two evaluations. Arithmetic that is a common
/// idiom, such as `$x * $x` and `$s . $s`, is not reported.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a comparison or logical operator has the same operand on both sides",
        ))
    }
}

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let reported = matches!(
                op.op.kind(),
                EQ2 | NEQ
                    | EQ3
                    | NEQ2
                    | LT
                    | GT
                    | LT_EQ
                    | GT_EQ
                    | SPACESHIP
                    | AMP2
                    | PIPE2
                    | AND_KW
                    | OR_KW
                    | XOR_KW
                    | MINUS
                    | SLASH
                    | PERCENT
                    | CARET
                    | QUESTION2
            );
            if !reported || !same_tokens_any_case(op.left, op.right) || may_vary(op.left) || recovered(expr) {
                continue;
            }
            let operator = String::from_utf8_lossy(op.op.text()).into_owned();
            let text = snippet(op.left);
            cx.report(expr, format!("both operands of `{operator}` are `{text}`"))
                .note(
                    "the result does not depend on the operand; one side was probably meant to be different",
                )
                .emit();
        }
    }
}
