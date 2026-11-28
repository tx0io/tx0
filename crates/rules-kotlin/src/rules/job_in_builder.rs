use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `launch(Job()) { ... }` or `withContext(SupervisorJob()) { ... }`: the job in the context
/// becomes the parent of the new coroutine, replacing the job of the scope. The coroutine is
/// then no longer cancelled with its scope, and the scope does not wait for it, which breaks
/// structured concurrency. Passing a job is meant for creating a scope, as in
/// `CoroutineScope(SupervisorJob())`, which is not reported.
///
/// Reported for `launch`, `async`, `withContext`, `produce` and `actor` when the context
/// argument is, or adds, a call to `Job()` or `SupervisorJob()`.
pub(crate) struct JobInBuilder(RuleInfo);

impl JobInBuilder {
    pub(crate) fn new() -> Self {
        Self(info(
            "job-passed-to-coroutine-builder",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a new `Job` is passed to a coroutine builder, cutting the coroutine off from its parent",
        ))
    }
}

impl Default for JobInBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JobInBuilder {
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
            if !matches!(name, "launch" | "async" | "withContext" | "produce" | "actor") {
                continue;
            }
            let Some(context) = call.arg(0, "context") else { continue };
            let Some(job) = new_job(context) else { continue };
            cx.report(
                job,
                format!("`{}` passed to `{name}` replaces the parent job of the coroutine", one_line(job)),
            )
            .note("the coroutine is no longer cancelled with its scope nor waited for by it")
            .emit();
        }
    }
}

/// A call to `Job()` or `SupervisorJob()` in a context expression, possibly added to others.
fn new_job(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let expr = unparen(expr);
    match expr.kind() {
        CALL_EXPR => {
            let call = Call::of(expr)?;
            (call.callee.kind() == NAME_REF && matches!(call.name(), Some("Job" | "SupervisorJob")))
                .then_some(expr)
        }
        BINARY_EXPR if operator(expr).is_some_and(|op| op.kind() == PLUS) => {
            expr.children().find_map(new_job)
        }
        _ => None,
    }
}
