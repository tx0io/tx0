use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASYNC_KW, BREAK_STMT, CLASS_DEF, CONTINUE_STMT, FOR_STMT, FUNCTION_DEF, LAMBDA_EXPR, RETURN_STMT,
    WHILE_STMT, WITH_ITEM, WITH_STMT,
};
use tx0_rule::{Context, Rule};

use crate::api::callee_last;

use super::info;

/// Leaving an `async with` task group does not stop its tasks: the jump waits until all of
/// them finish, so an early `return` meant to give up does not, and a `break` out of a loop
/// can hang. Cancelling the group's scope first makes the exit happen at once.
pub(crate) struct JumpOutOfTaskGroup(RuleInfo);

impl JumpOutOfTaskGroup {
    pub(crate) fn new() -> Self {
        Self(info(
            "jump-out-of-task-group",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`return`, `break` or `continue` leaves a task group or nursery block, which still waits for every task first",
        ))
    }
}

impl Default for JumpOutOfTaskGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JumpOutOfTaskGroup {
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
        for stmt in cx.nodes_of(RETURN_STMT).chain(cx.nodes_of(BREAK_STMT)).chain(cx.nodes_of(CONTINUE_STMT))
        {
            let loop_jump = stmt.kind() != RETURN_STMT;
            for ancestor in stmt.ancestors() {
                let kind = ancestor.kind();
                if [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&kind)
                    || loop_jump && (kind == FOR_STMT || kind == WHILE_STMT)
                {
                    break;
                }
                if kind != WITH_STMT || ancestor.child_token(ASYNC_KW).is_none() {
                    continue;
                }
                let group = ancestor.children().filter(|c| c.kind() == WITH_ITEM).any(|item| {
                    item.first_child().is_some_and(|call| {
                        matches!(
                            callee_last(call),
                            Some(b"TaskGroup" | b"open_nursery" | b"create_task_group")
                        )
                    })
                });
                if group {
                    cx.report(stmt, "leaving the task group still waits for all of its tasks").emit();
                    break;
                }
            }
        }
    }
}
