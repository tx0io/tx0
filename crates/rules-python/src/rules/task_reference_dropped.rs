use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;
use crate::syntax::unparen;

/// `asyncio.create_task(worker())` on a line of its own: the event loop keeps only a weak
/// reference to its tasks, so a task that nothing else refers to can be collected before
/// it finishes, and its exceptions are never seen. The standard library's documentation
/// asks callers to keep a reference, for example in a set that the task removes itself
/// from when it is done.
///
/// Tasks started through a `TaskGroup`, which keeps them, are not reported.
pub(crate) struct TaskReferenceDropped(RuleInfo);

impl TaskReferenceDropped {
    pub(crate) fn new() -> Self {
        Self(info(
            "task-reference-dropped",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the task `asyncio.create_task` returns is not kept anywhere",
        ))
    }
}

impl Default for TaskReferenceDropped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TaskReferenceDropped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["asyncio.create_task", "asyncio.ensure_future"]) {
            let Some(parent) = call.parent() else { continue };
            if parent.kind() != EXPR_STMT || parent.first_child().map(unparen) != Some(call) {
                continue;
            }
            cx.report(
                call,
                format!("the task from `{name}` is not kept, so it can be collected before it finishes"),
            )
            .note("keep a reference to the task until it is done")
            .emit();
        }
    }
}
