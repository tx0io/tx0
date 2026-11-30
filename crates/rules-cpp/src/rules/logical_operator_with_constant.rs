use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{AMP2, BINARY_EXPR, PIPE2};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{literal_token, operation, unparen};

/// `if (flags && 0x40)`: a logical operator turns the constant into "true", so the
/// condition tests only `flags`; the bit was meant to be tested with `&`.
pub(crate) struct LogicalOperatorWithConstant(RuleInfo);

impl LogicalOperatorWithConstant {
    pub(crate) fn new() -> Self {
        Self(info(
            "logical-operator-with-constant",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`&&` or `||` has an integer literal other than 0 or 1 as an operand, where a bitwise operator was likely meant",
        ))
    }
}

impl Default for LogicalOperatorWithConstant {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LogicalOperatorWithConstant {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(BINARY_EXPR)
            .filter(|e| operation(*e).is_some_and(|o| o.op() == AMP2 || o.op() == PIPE2))
            .collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            let constant = [op.left, op.right].into_iter().find(|side| {
                let side = unparen(*side);
                literal_token(side).is_some_and(|t| t.kind() == tx0_cpp::kind::INT_LITERAL)
                    && crate::facts::constant(side).is_some_and(|v| v > 1)
            });
            let Some(constant) = constant else { continue };
            // `a < 0x800 && b > 2` may be read as a template argument list; such an
            // operator is not the one written.
            if expr.ancestors().any(|a| a.kind() == tx0_cpp::kind::TEMPLATE_ARGS)
                || !super::as_written(&scopes, expr)
            {
                continue;
            }
            let shown = cx.one_line(constant);
            let operator = String::from_utf8_lossy(op.operator.text()).into_owned();
            let bitwise = if op.op() == AMP2 { "&" } else { "|" };
            cx.report(expr, format!("`{operator}` treats `{shown}` as true; `{bitwise}` was likely meant"))
                .emit();
        }
    }
}
