use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::PRIVATE_KW;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::has_modifier;
use crate::syntax::{calls_named, enclosing, holds_monitor};

/// `wait()`, `notify()` and `notifyAll()` throw `IllegalMonitorStateException` unless the
/// thread holds the object's monitor, so they belong inside `synchronized` code.
///
/// Reported are calls outside any `synchronized` block or method around them in the same
/// body. Private methods are left alone, since they are often called only from
/// synchronized code.
pub(crate) struct MonitorWithoutLock(RuleInfo);

impl MonitorWithoutLock {
    pub(crate) fn new() -> Self {
        Self(info(
            "monitor-without-lock",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "`wait`, `notify` or `notifyAll` is called outside `synchronized` code",
        ))
    }
}

impl Default for MonitorWithoutLock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MonitorWithoutLock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["wait", "notify", "notifyAll"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["wait", "notify", "notifyAll"]) {
            let monitor = (call.named("wait") && call.arg_count() <= 2)
                || ((call.named("notify") || call.named("notifyAll")) && call.arg_count() == 0);
            if !monitor || holds_monitor(expr) {
                continue;
            }
            let method = enclosing(expr).find(|a| a.kind() == tx0_java::kind::METHOD_DECL);
            if method.is_none_or(|m| has_modifier(m, PRIVATE_KW)) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(expr, format!("`{name}` is called without holding the monitor"))
                .note("it throws `IllegalMonitorStateException` outside `synchronized` code")
                .emit();
        }
    }
}
