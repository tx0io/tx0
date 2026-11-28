use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, CATCH_CLAUSE, CATCH_DECL};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, TriviaClass};

use super::info;
use crate::types::{type_child, type_text};

/// `catch (IOException) { }` hides the failure: the program goes on as if the call had
/// worked, and nobody learns why it later misbehaves. A block with a comment says why the
/// exception does not matter and is left alone, as are clauses for exceptions that are
/// routinely ignored: `OperationCanceledException`, `TaskCanceledException`,
/// `ThreadAbortException` and `ObjectDisposedException`.
pub(crate) struct EmptyCatch(RuleInfo);

impl EmptyCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell", "cwe-390"],
            "an exception is caught and ignored without a comment",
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
        const IGNORABLE: [&str; 4] = [
            "OperationCanceledException",
            "TaskCanceledException",
            "ThreadAbortException",
            "ObjectDisposedException",
        ];
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(block) = clause.child(BLOCK) else { continue };
            if block.children().next().is_some() || has_comment(block) {
                continue;
            }
            let caught = clause.child(CATCH_DECL).and_then(type_child).map(type_text).unwrap_or_default();
            if IGNORABLE.iter().any(|i| caught.ends_with(i)) {
                continue;
            }
            cx.report(block, "the exception is caught and ignored")
                .note("handle it, or say in a comment why it can be ignored")
                .emit();
        }
    }
}

/// Whether a node has a comment among its trivia, up to and including its last token.
fn has_comment(node: SyntaxNode<'_>) -> bool {
    node.tokens().any(|t| t.leading_trivia().any(|p| p.class() == TriviaClass::Comment))
}
