use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `CoroutineScope(Dispatchers.IO).launch { ... }` creates a scope and drops it at once, so the
/// coroutine is as unowned as one in `GlobalScope`: nothing cancels it or waits for it. A scope
/// is meant to be kept and cancelled when the work it owns ends.
pub(crate) struct UnscopedCoroutineScope(RuleInfo);

impl UnscopedCoroutineScope {
    pub(crate) fn new() -> Self {
        Self(info(
            "throwaway-coroutine-scope",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a coroutine is started in a scope created on the spot, which nothing keeps to cancel",
        ))
    }
}

impl Default for UnscopedCoroutineScope {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnscopedCoroutineScope {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !Imports::of(cx).uses_package("kotlinx.coroutines") {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "launch" | "async") {
                continue;
            }
            let Some(scope) = call.receiver().and_then(Call::of) else { continue };
            if scope.callee.kind() != NAME_REF
                || !matches!(scope.name(), Some("CoroutineScope" | "MainScope"))
            {
                continue;
            }
            // A scope made from the context of a running coroutine is a child of its job; only a
            // scope made of dispatchers and names alone has no owner.
            let ownerless = scope.args().iter().all(|a| no_job(*a));
            if !ownerless {
                continue;
            }
            cx.report(call.callee, format!("`{name}` runs in a scope that is created here and never kept"))
                .note("keep the scope and cancel it when the work ends, or use a scope that has an owner")
                .emit();
        }
    }
}

/// Whether a context expression is made only of dispatchers and coroutine names, which
/// bring no job.
fn no_job(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        DOT_EXPR => expr.first_child().is_some_and(|r| names(r, "Dispatchers")),
        CALL_EXPR => {
            Call::of(expr).is_some_and(|c| c.callee.kind() == NAME_REF && c.name() == Some("CoroutineName"))
        }
        BINARY_EXPR => operator(expr).is_some_and(|op| op.kind() == PLUS) && expr.children().all(no_job),
        _ => false,
    }
}
