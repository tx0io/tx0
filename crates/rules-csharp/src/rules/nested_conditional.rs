use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::CONDITIONAL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::unparen;

/// `a ? b : c ? d : e` has to be untangled by its reader; a `switch` expression or `if`
/// statements show the cases side by side.
pub(crate) struct NestedConditional(RuleInfo);

impl NestedConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-conditional",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a conditional expression is nested in another",
        ))
    }
}

impl Default for NestedConditional {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedConditional {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let nested = expr.children().skip(1).any(|c| unparen(c).kind() == CONDITIONAL_EXPR);
            if nested && expr.parent().is_none_or(|p| unparen(p).kind() != CONDITIONAL_EXPR) {
                cx.report(expr, "a conditional expression is nested in another").emit();
            }
        }
    }
}
