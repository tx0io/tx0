use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CATCH_BLOCK, EXCEPTION_HANDLER, RAISE_STMT, THROW_STMT};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::ROUTINES;

/// `RAISE;` and `THROW;` without arguments raise the current error again, which exists only
/// in an exception handler or `CATCH` block; elsewhere Oracle and SQL Server reject them.
pub(crate) struct ReraiseOutsideHandler(RuleInfo);

impl ReraiseOutsideHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "reraise-outside-handler",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a bare `RAISE` or `THROW`, which raises the current error again, is outside an error handler",
        ))
    }
}

impl Default for ReraiseOutsideHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReraiseOutsideHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let nodes: Vec<SyntaxNode<'_>> = cx.nodes_of(RAISE_STMT).chain(cx.nodes_of(THROW_STMT)).collect();
        for node in nodes {
            if node.tokens().count() != 1 {
                continue;
            }
            let inside = node
                .ancestors()
                .take_while(|a| !ROUTINES.contains(&a.kind()))
                .any(|a| a.kind() == EXCEPTION_HANDLER || a.kind() == CATCH_BLOCK);
            if !inside {
                super::report(cx, node, "there is no current error to raise again outside a handler").emit();
            }
        }
    }
}
