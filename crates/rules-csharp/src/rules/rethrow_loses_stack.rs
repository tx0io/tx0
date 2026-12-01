use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, CATCH_DECL, NAME, NAME_REF, THROW_STMT};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{in_catch, text, unparen};

/// Inside `catch (Exception ex)`, `throw ex;` throws the exception as if it started here: the
/// stack trace that showed where it came from is replaced. `throw;` rethrows it with the trace
/// intact; to add context, throw a new exception with `ex` as its inner exception.
pub(crate) struct RethrowLosesStack(RuleInfo);

impl RethrowLosesStack {
    pub(crate) fn new() -> Self {
        Self(info(
            "rethrow-loses-stack",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a caught exception is thrown again with `throw ex;`, which loses its stack trace",
        ))
    }
}

impl Default for RethrowLosesStack {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RethrowLosesStack {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(THROW_STMT) {
            let Some(value) = stmt.first_child().map(unparen) else { continue };
            if value.kind() != NAME_REF {
                continue;
            }
            let Some(clause) = in_catch(stmt) else { continue };
            let Some(caught) = clause.child(CATCH_DECL).and_then(|d| d.child(NAME)) else { continue };
            if caught.text() != value.text() || assigned_in(clause, caught.text()) {
                continue;
            }
            let shown = text(value);
            cx.report(stmt, format!("`throw {shown};` replaces the stack trace of the caught exception"))
                .note("use `throw;` to rethrow it unchanged")
                .fix(Applicability::Safe, "rethrow with `throw;`", vec![replace(stmt, "throw;")])
                .emit();
        }
    }
}

/// Whether a catch clause assigns to its variable.
fn assigned_in(clause: SyntaxNode<'_>, name: &[u8]) -> bool {
    clause.descendants().any(|n| n.kind() == ASSIGN_EXPR && n.first_child().is_some_and(|l| l.text() == name))
}
