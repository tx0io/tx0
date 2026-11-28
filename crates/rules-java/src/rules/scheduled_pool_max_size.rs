use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;
use crate::scope::Scopes;
use crate::types::is_class;

/// A `ScheduledThreadPoolExecutor` acts as a pool of fixed size: its queue is unbounded,
/// so it never grows past the core size, and the documentation says that adjusting the
/// maximum size has no useful effect. `setCorePoolSize` is what changes its size.
///
/// Reported is `setMaximumPoolSize` on a variable or instance creation of
/// `ScheduledThreadPoolExecutor`.
pub(crate) struct ScheduledPoolMaxSize(RuleInfo);

impl ScheduledPoolMaxSize {
    pub(crate) fn new() -> Self {
        Self(info(
            "scheduled-pool-max-size",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the maximum pool size of a ScheduledThreadPoolExecutor is set, which has no effect",
        ))
    }
}

impl Default for ScheduledPoolMaxSize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ScheduledPoolMaxSize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["setMaximumPoolSize"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setMaximumPoolSize"]) {
            if call
                .receiver
                .is_some_and(|r| is_class(&scopes, r, "java.util.concurrent.ScheduledThreadPoolExecutor"))
            {
                found.push((
                    node,
                    "a `ScheduledThreadPoolExecutor` never grows past its core size, so this has no effect",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
