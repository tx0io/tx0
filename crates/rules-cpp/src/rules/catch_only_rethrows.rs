use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{CATCH_CLAUSE, COMPOUND_STMT, EXPR_STMT, THROW_EXPR, TRY_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// A `try` whose handlers all consist of `throw;` passes every exception on unchanged; the
/// code behaves the same without the `try` and its handlers.
pub(crate) struct CatchOnlyRethrows(RuleInfo);

impl CatchOnlyRethrows {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-only-rethrows",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "every handler of a `try` only rethrows, so the `try` has no effect",
        ))
    }
}

impl Default for CatchOnlyRethrows {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchOnlyRethrows {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("catch") {
            return;
        }
        for statement in cx.nodes_of(TRY_STMT) {
            let clauses: Vec<_> = statement.children().filter(|c| c.kind() == CATCH_CLAUSE).collect();
            let rethrows = |clause: &tx0_syntax::SyntaxNode<'_>| {
                let Some(block) = clause.child(COMPOUND_STMT) else { return false };
                let statements: Vec<_> = block.children().collect();
                matches!(statements.as_slice(), [only] if only.kind() == EXPR_STMT
                    && only.first_child().is_some_and(|t| t.kind() == THROW_EXPR && t.first_child().is_none()))
            };
            if clauses.is_empty() || !clauses.iter().all(rethrows) {
                continue;
            }
            let at = clauses[0]
                .child(COMPOUND_STMT)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .unwrap_or(clauses[0]);
            cx.report(at, "this handler only rethrows, as do all handlers of the `try`")
                .note("remove the `try` and its handlers")
                .emit();
        }
    }
}
