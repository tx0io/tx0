use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, CATCH_CLAUSE, PARAM, THROW_STMT, TRY_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};

/// `catch (IOException e) { throw e; }` does nothing that leaving the clause out would not:
/// the exception goes on as it came.
///
/// Only the last `catch` clause of a `try` statement is reported, and only when every
/// clause before it rethrows too: before a later clause, rethrowing keeps that clause from
/// catching the exception, which can be the point.
pub(crate) struct CatchRethrow(RuleInfo);

impl CatchRethrow {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-rethrow",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `catch` clause only rethrows the exception it caught",
        ))
    }
}

impl Default for CatchRethrow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchRethrow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TRY_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(TRY_STMT) {
            let clauses: Vec<SyntaxNode<'_>> = stmt.children().filter(|c| c.kind() == CATCH_CLAUSE).collect();
            let Some(last) = clauses.last() else { continue };
            if !clauses.iter().all(|c| rethrows(&scopes, *c)) {
                continue;
            }
            cx.report(*last, "this `catch` clause only rethrows the exception")
                .note("leaving it out has the same effect")
                .emit();
        }
    }
}

/// Whether the block of a clause is only `throw e;` for its own parameter.
fn rethrows(scopes: &Scopes<'_>, clause: SyntaxNode<'_>) -> bool {
    let (Some(param), Some(block)) = (clause.child(PARAM), clause.child(BLOCK)) else { return false };
    let mut statements = block.children();
    let (Some(throw), None) = (statements.next(), statements.next()) else { return false };
    if throw.kind() != THROW_STMT || crate::decl::has_comment(block) {
        return false;
    }
    let Some(thrown) = throw.first_child() else { return false };
    matches!(scopes.resolve(thrown), Target::Variable(v) if v.node == param)
}
