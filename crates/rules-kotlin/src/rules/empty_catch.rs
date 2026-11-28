use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `catch (e: IOException) {}` drops the failure: nothing is logged, retried or reported, and
/// the program goes on as if the call had worked. A comment in the block saying why, or naming
/// the variable `_`, `ignored` or `expected`, marks the silence as intended and is not
/// reported.
pub(crate) struct EmptyCatch(RuleInfo);

impl EmptyCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `catch` block is empty, so the exception disappears without a trace",
        ))
    }
}

impl Default for EmptyCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(block) = clause.child(BLOCK) else { continue };
            if block.first_child().is_some() || has_comment(block) {
                continue;
            }
            let Some(param) = clause.child(PARAM) else { continue };
            let name = param.child(NAME).map_or("", text);
            if matches!(name, "_" | "ignored" | "ignore" | "expected" | "unused")
                || name.starts_with("ignored")
            {
                continue;
            }
            cx.report(clause, "the exception is caught and dropped without a trace")
                .note("handle it, log it, or say in a comment why it can be ignored")
                .emit();
        }
    }
}

/// Whether a block holds a comment.
fn has_comment(block: SyntaxNode<'_>) -> bool {
    block.tokens().any(|t| t.leading_trivia().any(|p| p.class() == tx0_syntax::TriviaClass::Comment))
}
