use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::CONDITIONAL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{is_body, unparen};

/// `a ? b ? x : y : z` puts a conditional expression inside another one: which `:` belongs
/// to which `?` takes effort to see, and a mistake in it is easy to miss. An `if` chain, a
/// `switch` or a well-named local variable reads in one pass.
///
/// Reported is the inner conditional, when it is an operand of the outer one, not counting
/// conditionals inside lambdas or anonymous classes.
pub(crate) struct NestedConditional(RuleInfo);

impl NestedConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-conditional",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a conditional expression is nested inside another one",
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
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let outer = expr.ancestors().take_while(|a| !is_body(*a)).find(|a| a.kind() == CONDITIONAL_EXPR);
            let Some(outer) = outer else { continue };
            let direct = outer.children().any(|c| unparen(c) == expr);
            if !direct {
                continue;
            }
            cx.report(expr, "this conditional expression is nested inside another one")
                .label(outer, "the outer conditional")
                .note("an `if` chain or a local variable reads more easily")
                .emit();
        }
    }
}
