use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{AWAIT_EXPR, BLOCK, EXCEPT_CLAUSE, EXPR_STMT, RAISE_STMT, TRY_STMT};
use tx0_rule::{Context, Rule};

use crate::defs::nodes_within;

use super::info;

/// Cancelling a task raises `asyncio.CancelledError` (or `trio.Cancelled`) inside it; code that
/// catches it and carries on breaks timeouts, task groups and shutdown, which wait for the
/// cancellation to finish. Cleanup belongs in `finally`, or the handler re-raises. The common
/// case of awaiting a task that the code itself just cancelled is left alone.
pub(crate) struct CancellationSwallowed(RuleInfo);

impl CancellationSwallowed {
    pub(crate) fn new() -> Self {
        Self(info(
            "cancellation-swallowed",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an `except` clause catches the cancellation exception and does not raise it again, so the task keeps running after being cancelled",
        ))
    }
}

impl Default for CancellationSwallowed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CancellationSwallowed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("CancelledError") && !cx.text().contains("Cancelled") {
            return;
        }
        for clause in cx.nodes_of(EXCEPT_CLAUSE) {
            let Some(types) = clause.first_child().filter(|c| c.kind() != BLOCK) else { continue };
            let text = types.text();
            let cancels =
                text.ends_with(b"CancelledError") || text == b"trio.Cancelled" || text == b"Cancelled";
            if !cancels {
                continue;
            }
            let Some(block) = clause.child(BLOCK) else { continue };
            let stop =
                [tx0_python::kind::FUNCTION_DEF, tx0_python::kind::CLASS_DEF, tx0_python::kind::LAMBDA_EXPR];
            if nodes_within(block, &stop).any(|n| n.kind() == RAISE_STMT) {
                continue;
            }
            let awaits_task = clause.parent().filter(|t| t.kind() == TRY_STMT).and_then(|t| t.child(BLOCK)).is_some_and(|body| {
                let statements: Vec<_> = body.children().collect();
                matches!(statements.as_slice(), [only] if only.kind() == EXPR_STMT && only.first_child().is_some_and(|e| e.kind() == AWAIT_EXPR && e.first_child().is_some_and(|t| t.kind() != tx0_python::kind::CALL_EXPR)))
            });
            if !awaits_task {
                cx.report(types, "the cancellation is caught and not raised again, so the task goes on")
                    .emit();
            }
        }
    }
}
