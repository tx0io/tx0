use tx0_c::kind::{COMPOUND_STMT, DO_STMT, FOR_STMT, IF_STMT, WHILE_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::TriviaClass;

use super::{as_written, info};
use crate::scope::Scopes;

/// `if (err) { }`: an empty body does nothing, and without a comment a reader cannot tell
/// whether something is missing. A comment saying why nothing happens settles it.
pub(crate) struct EmptyBlock(RuleInfo);

impl EmptyBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-block",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the body of an `if`, `else` or loop is an empty block without a comment",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPOUND_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for block in cx.nodes_of(COMPOUND_STMT) {
            let Some(parent) = block.parent() else { continue };
            if ![IF_STMT, FOR_STMT, WHILE_STMT, DO_STMT].contains(&parent.kind())
                || block.first_child().is_some()
            {
                continue;
            }
            let commented = block.tokens().any(|t| {
                t.leading_trivia()
                    .any(|p| p.class() == TriviaClass::Comment || p.kind() == tx0_c::kind::INACTIVE)
            });
            if commented || !as_written(&scopes, block) {
                continue;
            }
            cx.report(block, "this block is empty")
                .note("add what is missing, or a comment that says why nothing happens")
                .emit();
        }
    }
}
