use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::calls_named;

/// `e.printStackTrace()` writes to the standard error stream, which servers and libraries
/// often do not show or keep, and bypasses the logging the program configured. Logging the
/// exception, or passing it on, keeps it where someone will find it.
pub(crate) struct PrintStackTrace(RuleInfo);

impl PrintStackTrace {
    pub(crate) fn new() -> Self {
        Self(info(
            "print-stack-trace",
            Tier::Strict,
            Level::Warning,
            &["smell", "cwe-209"],
            "an exception is printed to standard error with `printStackTrace()`",
        ))
    }
}

impl Default for PrintStackTrace {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrintStackTrace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["printStackTrace"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["printStackTrace"]) {
            if call.named("printStackTrace") && call.arg_count() == 0 && call.receiver.is_some() {
                cx.report(expr, "the exception is printed to standard error")
                    .note("log it or pass it on instead")
                    .emit();
            }
        }
    }
}
