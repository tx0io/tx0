use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CASE_EXPR, CASE_STMT, WHEN_CLAUSE};
use tx0_syntax::SyntaxNode;
use tx0_syntax::shape::SeenTokens;

use super::info;
use crate::syntax::{code_hash, same_code};

/// `CASE WHEN a = 1 THEN 'x' WHEN a = 1 THEN 'y'`: the same condition, or the same value
/// of a simple `CASE`, appears twice. The second branch can never be taken.
pub(crate) struct DuplicateWhenBranch(RuleInfo);

impl DuplicateWhenBranch {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-when-branch",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `CASE` tests the same condition twice, so the later branch is never taken",
        ))
    }
}

impl Default for DuplicateWhenBranch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateWhenBranch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let cases: Vec<SyntaxNode<'_>> = cx.nodes_of(CASE_EXPR).chain(cx.nodes_of(CASE_STMT)).collect();
        for case in cases {
            let conditions: Vec<SyntaxNode<'_>> = case
                .children()
                .filter(|c| c.kind() == WHEN_CLAUSE)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .collect();
            let mut seen = SeenTokens::with(code_hash, same_code);
            for condition in &conditions {
                if let Some(first) = seen.find(*condition) {
                    super::report(cx, *condition, "this condition was already tested by an earlier branch")
                        .label(first, "tested here first")
                        .emit();
                }
                seen.push(*condition);
            }
        }
    }
}
