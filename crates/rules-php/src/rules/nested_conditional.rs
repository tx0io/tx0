use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{CONDITIONAL_EXPR, PAREN_EXPR};
use tx0_rule::{Context, Rule};

use super::info;

/// `$a ? ($b ? 1 : 2) : 3`: a conditional expression inside another is hard to read and
/// easy to get wrong; an `if` or a `match` says the same plainly.
pub(crate) struct NestedConditional(RuleInfo);

impl NestedConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-conditional",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression is nested in another",
        ))
    }
}

impl Rule for NestedConditional {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(CONDITIONAL_EXPR)
            .filter(|e| {
                let mut node = *e;
                while let Some(p) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
                    node = p;
                }
                node.parent().is_some_and(|p| p.kind() == CONDITIONAL_EXPR)
            })
            .collect();
        let mut symbols = crate::syntax::Symbols::default();
        for node in found {
            let Some(span) = crate::syntax::token_span(node, tx0_php::kind::QUESTION) else { continue };
            cx.report_span(span, symbols.of(node), "this conditional expression is nested in another")
                .note("use an if statement or a match")
                .emit();
        }
    }
}
