use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CASE_EXPR, ELSE_CLAUSE, WHEN_CLAUSE};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::same_code;

/// `CASE WHEN a THEN 1 WHEN b THEN 1 ELSE 1 END`: every branch gives the same result, so
/// the conditions decide nothing. A branch was probably meant to give another value.
pub(crate) struct IdenticalCaseResults(RuleInfo);

impl IdenticalCaseResults {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-case-results",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "every branch of a `CASE` expression gives the same result",
        ))
    }
}

impl Default for IdenticalCaseResults {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalCaseResults {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for case in cx.nodes_of(CASE_EXPR) {
            let mut results: Vec<SyntaxNode<'_>> = case
                .children()
                .filter(|c| c.kind() == WHEN_CLAUSE)
                .filter_map(|w| w.children().nth(1))
                .collect();
            let Some(otherwise) = case.child(ELSE_CLAUSE).and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            results.push(otherwise);
            if results.len() >= 2 && results.iter().all(|r| same_code(*r, results[0])) {
                super::report(cx, case, "every branch of this `CASE` gives the same result").emit();
            }
        }
    }
}
