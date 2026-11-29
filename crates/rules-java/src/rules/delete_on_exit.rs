use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;

/// `file.deleteOnExit()` remembers the path until the virtual machine shuts down, and
/// there is no way to forget it again; in a server that runs for months, every call adds
/// to a list that only grows, and the files stay on disk if the JVM crashes. Deleting the
/// file when it is no longer needed avoids both.
///
/// Reported is a call of `deleteOnExit()`.
pub(crate) struct DeleteOnExit(RuleInfo);

impl DeleteOnExit {
    pub(crate) fn new() -> Self {
        Self(info(
            "exit-time-deletion",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a file is marked with deleteOnExit, which keeps its name in memory until the JVM stops",
        ))
    }
}

impl Default for DeleteOnExit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeleteOnExit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["deleteOnExit"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["deleteOnExit"]) {
            if call.arg_count() == 0 && call.receiver.is_some() {
                found.push((node, "`deleteOnExit` keeps the path in memory until the JVM stops"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
