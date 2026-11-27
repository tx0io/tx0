use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BLOCK, ELSE_CLAUSE, ELSEIF_CLAUSE, FOR_STMT, FOREACH_STMT, IF_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::has_comment;

/// `if ($x) {}`: an empty body of a branch or loop does nothing, and is usually left over
/// from an edit or a placeholder that was never filled. A comment in the block that says
/// why it is empty is enough to leave it alone.
pub(crate) struct EmptyBlock(RuleInfo);

impl EmptyBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a branch or loop has an empty body",
        ))
    }
}

impl Rule for EmptyBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(BLOCK)
            .filter(|b| b.first_child().is_none() && !has_comment(*b))
            .filter(|b| {
                b.parent().is_some_and(|p| {
                    matches!(
                        p.kind(),
                        IF_STMT | ELSEIF_CLAUSE | ELSE_CLAUSE | FOREACH_STMT | WHILE_STMT | FOR_STMT
                    )
                })
            })
            .collect();
        for node in found {
            cx.report(node, "this body is empty")
                .note("remove the branch or loop, or say in a comment why it is empty")
                .emit();
        }
    }
}
