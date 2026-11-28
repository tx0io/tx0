use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use crate::syntax::Call;

use super::info;

/// `Task.Delay` returns a task that completes later; it does not pause the caller. Called as a
/// statement, without `await` or `Wait`, it has no effect at all, which is almost always a
/// forgotten `await`.
pub(crate) struct DroppedDelay(RuleInfo);

impl DroppedDelay {
    pub(crate) fn new() -> Self {
        Self(info(
            "dropped-delay",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`Task.Delay` is called without awaiting the task, so nothing waits",
        ))
    }
}

impl Default for DroppedDelay {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DroppedDelay {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Delay"]) {
            return;
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            if call.named("Delay") && call.receiver_is(&["Task", "System.Threading.Tasks.Task"]) {
                cx.report(call.node, "the task of `Task.Delay` is dropped, so nothing waits")
                    .note("await it")
                    .emit();
            }
        }
    }
}
