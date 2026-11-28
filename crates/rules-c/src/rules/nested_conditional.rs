use tx0_c::kind::CONDITIONAL_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `a ? b : c ? d : e`: nested conditional expressions are hard to read and to get right;
/// an `if` chain or a helper says the same plainly.
pub(crate) struct NestedConditional(RuleInfo);

impl NestedConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-conditional",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a conditional expression is nested in another one",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let nested = expr.children().map(unparen).find(|c| c.kind() == CONDITIONAL_EXPR);
            let Some(inner) = nested else { continue };
            if !as_written(&scopes, expr) {
                continue;
            }
            cx.report(inner, "a conditional expression is nested in another one").emit();
        }
    }
}
