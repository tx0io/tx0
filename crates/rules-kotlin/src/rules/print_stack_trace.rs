use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `e.printStackTrace()` goes to standard error, outside the application's logging, where it is
/// easily lost and cannot be filtered or correlated. A logger keeps the failure with the rest
/// of the application's output.
pub(crate) struct PrintStackTrace(RuleInfo);

impl PrintStackTrace {
    pub(crate) fn new() -> Self {
        Self(info(
            "print-stack-trace",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`printStackTrace()` writes an exception to standard error instead of a log",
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

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("printStackTrace") || call.arg_count() != 0 || call.receiver().is_none() {
                continue;
            }
            cx.report(call.callee, "the exception goes to standard error, outside the logs")
                .note("log it with the application's logger")
                .emit();
        }
    }
}
