use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::LITERAL;
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, only_argument};
use crate::syntax::unparen;

use super::info;

/// Trio offers `trio.lowlevel.checkpoint()` and `AnyIO` `anyio.lowlevel.checkpoint()` to let other
/// tasks run and to check for cancellation; `sleep(0)` does the same as a side effect and
/// hides the intent.
pub(crate) struct SleepZeroCheckpoint(RuleInfo);

impl SleepZeroCheckpoint {
    pub(crate) fn new() -> Self {
        Self(info(
            "sleep-zero-checkpoint",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`trio.sleep(0)` or `anyio.sleep(0)` is awaited to yield to other tasks, where the checkpoint function says so",
        ))
    }
}

impl Default for SleepZeroCheckpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SleepZeroCheckpoint {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("sleep(0") {
            return;
        }
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["trio.sleep", "anyio.sleep"]) {
            let zero = only_argument(call)
                .map(unparen)
                .is_some_and(|a| a.kind() == LITERAL && matches!(a.text(), b"0" | b"0.0"));
            if zero {
                let library = name.split('.').next().unwrap_or("trio");
                cx.report(call, format!("`{library}.lowlevel.checkpoint()` yields to other tasks by name"))
                    .emit();
            }
        }
    }
}
