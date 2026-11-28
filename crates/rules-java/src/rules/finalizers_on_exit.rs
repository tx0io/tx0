use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;

/// `System.runFinalizersOnExit(true)` asks the runtime to run finalizers on objects that
/// other threads may still use, which can corrupt them or deadlock. It was deprecated for
/// that reason and removed in Java 11, so the call no longer compiles on a current JDK.
///
/// Reported is a call of `runFinalizersOnExit` on `System` or `Runtime`.
pub(crate) struct FinalizersOnExit(RuleInfo);

impl FinalizersOnExit {
    pub(crate) fn new() -> Self {
        Self(info(
            "finalizers-on-exit",
            Tier::Default,
            Level::Error,
            &["bug"],
            "runFinalizersOnExit is called, which is unsafe and no longer exists in current JDKs",
        ))
    }
}

impl Default for FinalizersOnExit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizersOnExit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["runFinalizersOnExit"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["runFinalizersOnExit"]) {
            if call.receiver.is_some_and(|r| {
                r.text() == b"System" || r.text() == b"Runtime" || r.text().ends_with(b"getRuntime()")
            }) {
                found.push((
                    node,
                    "`runFinalizersOnExit` can finalize live objects and was removed in Java 11",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
