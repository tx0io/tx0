use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CASE_EXPR, ELSE_CLAUSE, FALSE_KW, TRUE_KW, WHEN_CLAUSE};

use super::info;
use crate::syntax::literal_token;

/// `CASE WHEN cond THEN TRUE ELSE FALSE END` is `cond` itself, apart from NULL.
pub(crate) struct RedundantBooleanCase(RuleInfo);

impl RedundantBooleanCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-boolean-case",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `CASE` maps a condition to `TRUE` and `FALSE`, which the condition is already",
        ))
    }
}

impl Default for RedundantBooleanCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantBooleanCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for case in cx.nodes_of(CASE_EXPR) {
            let whens: Vec<_> = case.children().filter(|c| c.kind() == WHEN_CLAUSE).collect();
            let [when] = whens.as_slice() else { continue };
            if case.children().next().is_some_and(|c| c.kind() != WHEN_CLAUSE) {
                continue;
            }
            let boolean = |n: Option<tx0_syntax::SyntaxNode<'_>>| {
                n.and_then(literal_token)
                    .map(tx0_syntax::SyntaxToken::kind)
                    .filter(|k| *k == TRUE_KW || *k == FALSE_KW)
            };
            let then = boolean(when.children().nth(1));
            let otherwise = boolean(case.child(ELSE_CLAUSE).and_then(tx0_syntax::SyntaxNode::first_child));
            if then.is_some() && otherwise.is_some() && then != otherwise {
                super::report(cx, case, "this `CASE` gives the value of its condition; use the condition")
                    .emit();
            }
        }
    }
}
