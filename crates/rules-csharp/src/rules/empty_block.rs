use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, DIRECTIVE, FOR_STMT, FOR_UPDATE, FOREACH_STMT, IF_STMT, INACTIVE, WHILE_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::TriviaClass;

use super::info;
use crate::syntax::may_vary;

/// An empty `if`, `else` or loop body does nothing, and leaves the reader to guess whether
/// something was forgotten. A comment that says why the body is empty, or removing the
/// statement, answers that. Loops whose condition has an effect, such as `while
/// (reader.Read()) { }`, are left alone.
pub(crate) struct EmptyBlock(RuleInfo);

impl EmptyBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a branch or loop has an empty body without a comment",
        ))
    }
}

impl Default for EmptyBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx
            .nodes_of(IF_STMT)
            .chain(cx.nodes_of(WHILE_STMT))
            .chain(cx.nodes_of(FOR_STMT))
            .chain(cx.nodes_of(FOREACH_STMT))
        {
            for block in stmt.children().filter(|c| c.kind() == BLOCK) {
                if block.children().next().is_some()
                    || block.tokens().any(|t| {
                        t.leading_trivia().any(|p| {
                            p.class() == TriviaClass::Comment || p.kind() == DIRECTIVE || p.kind() == INACTIVE
                        })
                    })
                {
                    continue;
                }
                if stmt.kind() == WHILE_STMT && stmt.first_child().is_some_and(may_vary) {
                    continue;
                }
                if stmt.kind() == FOR_STMT && stmt.child(FOR_UPDATE).is_some_and(may_vary) {
                    continue;
                }
                cx.report(block, "this block is empty").note("say in a comment why, or remove it").emit();
            }
        }
    }
}
