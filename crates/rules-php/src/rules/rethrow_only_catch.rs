use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BLOCK, CATCH_CLAUSE, EXPR_STMT, THROW_EXPR, VARIABLE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{has_comment, variable_name};

/// `catch (Exception $e) { throw $e; }`: a catch that only throws the same exception again
/// does nothing but add noise, unless a later catch of the same `try` would otherwise take
/// the exception, which is then left alone.
pub(crate) struct RethrowOnlyCatch(RuleInfo);

impl RethrowOnlyCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "rethrow-only-catch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a catch block only rethrows what it caught",
        ))
    }
}

impl Rule for RethrowOnlyCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            // A later catch would take what this one lets through.
            if clause.next_sibling().is_some_and(|s| s.kind() == CATCH_CLAUSE) {
                continue;
            }
            let Some(caught) = clause.child(VARIABLE).and_then(variable_name) else { continue };
            let Some(block) = clause.child(BLOCK) else { continue };
            let stmts: Vec<_> = block.children().collect();
            let [stmt] = stmts.as_slice() else { continue };
            let thrown = (stmt.kind() == EXPR_STMT)
                .then(|| stmt.first_child())
                .flatten()
                .filter(|e| e.kind() == THROW_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .and_then(variable_name);
            if thrown == Some(caught) && !has_comment(block) {
                found.push(clause);
            }
        }
        for node in found {
            let symbol = crate::symbol(node);
            cx.report_span(
                crate::syntax::keyword_span(node),
                symbol,
                "this catch only rethrows the exception",
            )
            .note("remove the catch; the exception propagates anyway")
            .emit();
        }
    }
}
