use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::CATCH_CLAUSE;

use crate::decl;

/// `IllegalMonitorStateException` is thrown when `wait` or `notify` is called without
/// holding the monitor: a programming error that `synchronized` fixes. Catching it hides
/// the error and leaves the waiting thread without its notification.
///
/// Reported is a `catch` of `IllegalMonitorStateException`.
pub(crate) struct CaughtMonitorState(RuleInfo);

impl CaughtMonitorState {
    pub(crate) fn new() -> Self {
        Self(info(
            "caught-monitor-state",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an IllegalMonitorStateException is caught, which only signals a missing synchronized block",
        ))
    }
}

impl Default for CaughtMonitorState {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaughtMonitorState {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            for ty in decl::caught_types(clause) {
                if decl::simple_name(ty) == Some(b"IllegalMonitorStateException") {
                    found.push((ty, "this exception means a `synchronized` block is missing"));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
