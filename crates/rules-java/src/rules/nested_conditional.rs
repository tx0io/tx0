use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CONDITIONAL_EXPR, PAREN_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// `a ? b : c ? d : e` packs a chain of decisions into one expression, where it is easy to
/// misread which condition leads to which value. An `if` chain or a `switch` spells it out.
///
/// A conditional expression is reported when it is an operand of another one, through
/// parentheses, unless a lambda or a class body lies between them.
pub(crate) struct NestedConditional(RuleInfo);

impl NestedConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-conditional",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression `?:` is nested in another one",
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
        let mut found = Vec::new();
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let mut parent = expr.parent();
            while let Some(p) = parent.filter(|p| p.kind() == PAREN_EXPR) {
                parent = p.parent();
            }
            if parent.is_some_and(|p| p.kind() == CONDITIONAL_EXPR) {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "this conditional expression is nested in another one").emit();
        }
    }
}
