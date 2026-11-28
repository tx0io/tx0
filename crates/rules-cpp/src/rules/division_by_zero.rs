use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{ASSIGN_EXPR, BINARY_EXPR, LITERAL, PERCENT, PERCENT_EQ, SLASH, SLASH_EQ};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `n / 0` or `n % 0`: integer division by zero is undefined behavior and traps on most
/// processors. Division of a floating value by `0.0` is defined and left alone.
pub(crate) struct DivisionByZero(RuleInfo);

impl DivisionByZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "division-by-zero",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-369"],
            "an integer is divided by a constant zero",
        ))
    }
}

impl Default for DivisionByZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DivisionByZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for kind in [BINARY_EXPR, ASSIGN_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(op) = operation(expr) else { continue };
                if ![SLASH, PERCENT, SLASH_EQ, PERCENT_EQ].contains(&op.op()) {
                    continue;
                }
                let divisor = unparen(op.right);
                if divisor.kind() != LITERAL || constant(divisor) != Some(0) || !as_written(&scopes, expr) {
                    continue;
                }
                cx.report(expr, "this divides by zero")
                    .note("integer division by zero is undefined and usually traps")
                    .emit();
            }
        }
    }
}
