use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ELSIF_CLAUSE, IF_STMT};
use tx0_syntax::SyntaxNode;
use tx0_syntax::shape::SeenTokens;

use super::info;
use crate::syntax::{code_hash, same_code};

/// `IF a THEN ... ELSIF a THEN ...`: a later branch tests a condition an earlier one tested,
/// so it is never taken.
pub(crate) struct DuplicateIfCondition(RuleInfo);

impl DuplicateIfCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-if-condition",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an `ELSIF` tests the same condition as an earlier branch, so it is never taken",
        ))
    }
}

impl Default for DuplicateIfCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateIfCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_STMT) {
            let mut conditions: Vec<SyntaxNode<'_>> = node.first_child().into_iter().collect();
            conditions.extend(
                node.children()
                    .filter(|c| c.kind() == ELSIF_CLAUSE)
                    .filter_map(tx0_syntax::SyntaxNode::first_child),
            );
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
