use tx0_c::kind::STMT_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `int y = ({ int t = f(); t * t; });` is a GNU extension that other compilers reject.
pub(crate) struct StatementExpression(RuleInfo);

impl StatementExpression {
    pub(crate) fn new() -> Self {
        Self(info(
            "statement-expression",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a block is used as an expression, `({ ... })`, an extension of GNU C",
        ))
    }
}

impl Default for StatementExpression {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StatementExpression {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(STMT_EXPR).collect();
        for expr in found {
            if super::as_written(&crate::scope::Scopes::of(cx), expr) {
                cx.report(expr, "a statement expression is an extension of GNU C").emit();
            }
        }
    }
}
