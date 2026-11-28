use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_named, one_line};
use crate::types::{Type, type_of};

/// `worker.wait()` or `worker.notify()` on a `Thread` uses the thread object as a monitor,
/// which the runtime uses itself: when a thread ends, it calls `notifyAll()` on its own
/// object, which wakes such waiters unexpectedly, and `join()` waits on it. A separate lock
/// object avoids the clash.
pub(crate) struct MonitorOnThread(RuleInfo);

impl MonitorOnThread {
    pub(crate) fn new() -> Self {
        Self(info(
            "monitor-on-thread",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "`wait`, `notify` or `notifyAll` is called on a `Thread`, whose monitor the runtime uses",
        ))
    }
}

impl Default for MonitorOnThread {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MonitorOnThread {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["wait", "notify", "notifyAll"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["wait", "notify", "notifyAll"]) {
            if !(call.named("wait") || call.named("notify") || call.named("notifyAll")) {
                continue;
            }
            let Some(receiver) = call.receiver else { continue };
            if type_of(&scopes, receiver) != Some(Type::Class("java.lang.Thread")) {
                continue;
            }
            let text = one_line(cx, receiver);
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(expr, format!("`{name}` uses the monitor of the thread `{text}`"))
                .note("the runtime notifies a thread's monitor when it ends; use a separate lock object")
                .emit();
        }
    }
}
