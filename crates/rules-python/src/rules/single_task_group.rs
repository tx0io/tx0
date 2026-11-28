use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, BLOCK, EXPR_STMT, WITH_ITEM, WITH_STMT};
use tx0_rule::{Context, Rule};

use crate::api::{callee_last, method_call};

use super::info;

/// `async with asyncio.TaskGroup() as tg: tg.create_task(work())` runs one task and waits for
/// it, the same as `await work()`, with more machinery and a harder traceback. Groups pay off
/// with several concurrent tasks.
pub(crate) struct SingleTaskGroup(RuleInfo);

impl SingleTaskGroup {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-task-group",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a task group or nursery starts only one task, which awaiting the coroutine directly does without the group",
        ))
    }
}

impl Default for SingleTaskGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleTaskGroup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("TaskGroup")
            && !cx.text().contains("nursery")
            && !cx.text().contains("task_group")
        {
            return;
        }
        for stmt in cx.nodes_of(WITH_STMT) {
            if stmt.child_token(ASYNC_KW).is_none() {
                continue;
            }
            let items: Vec<_> = stmt.children().filter(|c| c.kind() == WITH_ITEM).collect();
            let [item] = items.as_slice() else { continue };
            let Some(call) = item.first_child() else { continue };
            if !matches!(callee_last(call), Some(b"TaskGroup" | b"open_nursery" | b"create_task_group")) {
                continue;
            }
            let Some(group) = item.children().nth(1) else { continue };
            let Some(block) = stmt.child(BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            let [only] = statements.as_slice() else { continue };
            let starts = only.kind() == EXPR_STMT
                && only.first_child().and_then(method_call).is_some_and(|(receiver, method)| {
                    receiver.text() == group.text() && matches!(method, b"create_task" | b"start_soon")
                });
            if starts {
                cx.report(call, "a group that starts one task is the same as awaiting it").emit();
            }
        }
    }
}
