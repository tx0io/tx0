use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::PAREN_EXPR;

use super::info;

/// One pair of parentheses groups an expression; a second pair around the first changes
/// nothing and suggests a grouping that is not there.
///
/// Reported are parenthesized expressions directly inside another pair of parentheses.
pub(crate) struct DoubledParentheses(RuleInfo);

impl DoubledParentheses {
    pub(crate) fn new() -> Self {
        Self(info(
            "doubled-parentheses",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an expression is wrapped in two pairs of parentheses",
        ))
    }
}

impl Default for DoubledParentheses {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubledParentheses {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("((") {
            return;
        }
        for expr in cx.nodes_of(PAREN_EXPR) {
            if expr.parent().is_some_and(|p| p.kind() == PAREN_EXPR) {
                cx.report(expr, "these parentheses are inside another pair and change nothing").emit();
            }
        }
    }
}
