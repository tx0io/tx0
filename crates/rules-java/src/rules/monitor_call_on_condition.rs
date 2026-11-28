use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_named, one_line};
use crate::types::is_class;

/// `condition.wait()` on a `java.util.concurrent.locks.Condition` calls the `wait` every
/// object inherits, not the condition's own `await`: it needs the object's monitor, which
/// the code holding the `Lock` does not have, and throws `IllegalMonitorStateException`.
/// Likewise `notify` and `notifyAll` are meant to be `signal` and `signalAll`.
pub(crate) struct MonitorCallOnCondition(RuleInfo);

impl MonitorCallOnCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "monitor-call-on-condition",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "`wait` or `notify` is called on a lock `Condition`, where `await` or `signal` was meant",
        ))
    }
}

impl Default for MonitorCallOnCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MonitorCallOnCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["wait", "notify", "notifyAll"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["wait", "notify", "notifyAll"]) {
            let Some(receiver) = call.receiver else { continue };
            if !is_class(&scopes, receiver, "java.util.concurrent.locks.Condition") {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            let meant = match name.as_str() {
                "wait" => "await",
                "notify" => "signal",
                _ => "signalAll",
            };
            let text = one_line(cx, receiver);
            cx.report(expr, format!("`{text}.{name}` uses the object's monitor, not the condition"))
                .note(format!("`{meant}` is the method of the condition"))
                .emit();
        }
    }
}
