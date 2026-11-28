use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASYNC_KW, AWAIT_EXPR, BLOCK, EXPR_STMT, FUNCTION_DEF, PASS_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// `while not self.ready: await asyncio.sleep(0.1)` wakes up ten times a second to check, and
/// reacts up to a tenth of a second late. `asyncio.Event`, `trio.Event` or a condition variable
/// wake the waiter when the state actually changes.
pub(crate) struct SleepPollingInAsync(RuleInfo);

impl SleepPollingInAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "sleep-polling-in-async",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "an `async` function waits in a loop that only sleeps until a condition holds, where an event wakes it exactly when needed",
        ))
    }
}

impl Default for SleepPollingInAsync {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SleepPollingInAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("sleep(") || !cx.text().contains("async def") {
            return;
        }
        for stmt in cx.nodes_of(WHILE_STMT) {
            let Some(def) = stmt.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            if def.child_token(ASYNC_KW).is_none() {
                continue;
            }
            let Some(condition) = stmt.first_child() else { continue };
            if condition.text() == b"True" || condition.text() == b"1" {
                continue;
            }
            let Some(block) = stmt.child(BLOCK) else { continue };
            let statements: Vec<_> = block.children().filter(|s| s.kind() != PASS_STMT).collect();
            let [only] = statements.as_slice() else { continue };
            let sleeps = only.kind() == EXPR_STMT
                && only
                    .first_child()
                    .filter(|e| e.kind() == AWAIT_EXPR)
                    .and_then(tx0_syntax::SyntaxNode::first_child)
                    .is_some_and(|call| crate::api::callee_last(call) == Some(b"sleep"));
            if sleeps {
                cx.report(
                    condition,
                    "this loop polls with `sleep`; an event wakes the waiter when the state changes",
                )
                .emit();
            }
        }
    }
}
