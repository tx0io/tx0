use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, recovered};
use crate::types::{Type, type_of};

/// `thread.run()` runs the thread's task in the calling thread and returns when it is
/// done; no new thread starts. `thread.start()` starts one.
///
/// Only receivers whose type is known to be `java.lang.Thread` are reported. A subclass of
/// `Thread` may give `run` another meaning.
pub(crate) struct ThreadRun(RuleInfo);

impl ThreadRun {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-run",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "`Thread.run` is called where `start` was meant",
        ))
    }
}

impl Default for ThreadRun {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadRun {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("run") || call.arg_count() != 0 || recovered(expr) {
                continue;
            }
            let Some(receiver) = call.receiver else { continue };
            if type_of(&scopes, receiver) != Some(Type::Class("java.lang.Thread")) {
                continue;
            }
            let text = one_line(cx, receiver);
            cx.report(expr, format!("`{text}.run()` runs the task in the current thread"))
                .note("`start()` runs it in a new thread")
                .emit();
        }
    }
}
