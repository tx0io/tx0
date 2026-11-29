use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BINARY_EXPR, PREFIX_EXPR, TILDE};

use super::info;
use crate::syntax::{Constant, constant, operation, unparen};

/// Bitwise operators convert their operands to 32-bit integers, so `~~x` and `x | 0` drop
/// the fraction but also wrap large values: `2 ** 32 | 0` is `0`. `Math.trunc` truncates
/// any number correctly and says what it does.
///
/// Reported are double bitwise negations and `| 0`.
pub(crate) struct BitwiseTruncation(RuleInfo);

impl BitwiseTruncation {
    pub(crate) fn new() -> Self {
        Self(info(
            "bitwise-truncation",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a number is truncated with `~~x` or `x | 0`, which also wraps values beyond 32 bits",
        ))
    }
}

impl Default for BitwiseTruncation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BitwiseTruncation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            if operation(expr)
                .is_some_and(|o| o.operator == "|" && constant(o.right) == Some(Constant::Number(0.0)))
            {
                cx.report(expr, "`| 0` truncates to 32 bits; `Math.trunc` keeps large values").emit();
            }
        }
        if !cx.text().contains("~~") {
            return;
        }
        for expr in cx.nodes_of(PREFIX_EXPR) {
            let tilde = |n: tx0_syntax::SyntaxNode<'_>| {
                n.kind() == PREFIX_EXPR && n.first_token().is_some_and(|t| t.kind() == TILDE)
            };
            if tilde(expr)
                && expr.first_child().map(unparen).is_some_and(tilde)
                && !expr.parent().is_some_and(tilde)
            {
                cx.report(expr, "`~~` truncates to 32 bits; `Math.trunc` keeps large values").emit();
            }
        }
    }
}
