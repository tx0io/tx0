use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CONDITIONAL_EXPR, IF_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::unparen;

/// `a if x else b if y else c`: conditional expressions inside each other are read
/// left to right but evaluated by precedence, which few readers keep straight. An
/// `if` statement, or a lookup table, shows the cases one by one.
pub(crate) struct ConditionalInsideConditional(RuleInfo);

impl ConditionalInsideConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "conditional-inside-conditional",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a ternary `x if c else y` holds another ternary",
        ))
    }
}

impl Default for ConditionalInsideConditional {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionalInsideConditional {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let nested = expr.children().any(|c| unparen(c).kind() == CONDITIONAL_EXPR);
            let parent_is = expr
                .ancestors()
                .find(|a| a.kind() != tx0_python::kind::PAREN_EXPR)
                .is_some_and(|p| p.kind() == CONDITIONAL_EXPR);
            if !nested || parent_is {
                continue;
            }
            let Some(keyword) = expr.child_token(IF_KW) else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(expr),
                "this conditional expression has another one inside it",
            )
            .note("an `if` statement shows the cases one by one")
            .emit();
        }
    }
}
