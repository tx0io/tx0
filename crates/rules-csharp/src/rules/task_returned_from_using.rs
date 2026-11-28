use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, FINALLY_CLAUSE, LOCAL_DECL, RETURN_STMT, TRY_STMT, USING_KW, USING_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{BODIES, Call, in_async, unparen};

use super::info;

/// `using (var client = new Client()) { return client.SendAsync(); }` returns the task as soon
/// as the call starts it, and leaves the `using`, disposing the client, while the task still
/// runs. The same holds for a `try` with a `finally`. Making the method `async` and awaiting
/// the task keeps the resource alive until the work is done. The rule reports `return` of a
/// call whose name ends in `Async` inside `using` or `try ... finally`, or after a `using`
/// declaration, in a method that is not `async`.
pub(crate) struct TaskReturnedFromUsing(RuleInfo);

impl TaskReturnedFromUsing {
    pub(crate) fn new() -> Self {
        Self(info(
            "task-returned-from-using",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a method that is not `async` returns a task from inside a `using`, which disposes the resource before the task ends",
        ))
    }
}

impl Default for TaskReturnedFromUsing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TaskReturnedFromUsing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Async"]) {
            return;
        }
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(call) = ret.first_child().map(unparen).and_then(Call::of) else { continue };
            if !call.name.text().ends_with(b"Async") || in_async(ret) {
                continue;
            }
            let scoped = ret.ancestors().take_while(|a| !BODIES.contains(&a.kind())).any(|a| {
                a.kind() == USING_STMT
                    || (a.kind() == TRY_STMT && a.child(FINALLY_CLAUSE).is_some())
                    || (a.kind() == BLOCK
                        && a.children().take_while(|c| c.text_range().end <= ret.text_range().start).any(
                            |c| c.kind() == LOCAL_DECL && c.child_tokens().any(|t| t.kind() == USING_KW),
                        ))
            });
            if scoped {
                cx.report(ret, "the task is returned from inside a `using` or `finally` scope, which ends before the task does")
                    .note("make the method `async` and await the task")
                    .emit();
            }
        }
    }
}
