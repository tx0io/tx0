use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CONDITIONAL_EXPR;

use super::info;

/// Some teams avoid `?:` because nested or long conditional expressions are hard to read,
/// and an `if` statement shows the branches on lines of their own. This is a convention,
/// which is why the rule is only in the `all` tier.
///
/// Reported are all conditional expressions.
pub(crate) struct UsesTernary(RuleInfo);

impl UsesTernary {
    pub(crate) fn new() -> Self {
        Self(info(
            "uses-ternary",
            Tier::All,
            Level::Warning,
            &["style"],
            "a value is chosen with the conditional operator `?:`",
        ))
    }
}

impl Default for UsesTernary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UsesTernary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let Some(question) = expr.child_tokens().find(|t| t.kind() == tx0_ts::kind::QUESTION) else {
                continue;
            };
            cx.report_span(
                crate::syntax::token_span(question),
                crate::symbol(expr),
                "this value is chosen with `?:`",
            )
            .emit();
        }
    }
}
