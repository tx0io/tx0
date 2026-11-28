use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::news_of;

/// `ThreadGroup` was meant to manage threads together, but most of its methods are
/// deprecated, its counts are estimates, and it is not thread-safe, as its documentation
/// now says. Executors manage groups of threads.
///
/// Reported is the creation of a `ThreadGroup`.
pub(crate) struct ThreadGroupUse(RuleInfo);

impl ThreadGroupUse {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-thread-grouping",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a ThreadGroup is created, whose operations are mostly deprecated and unsafe",
        ))
    }
}

impl Default for ThreadGroupUse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadGroupUse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR]).tokens(&["ThreadGroup"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for new in news_of(cx, &["ThreadGroup"]) {
            found.push((new, "`ThreadGroup` is largely deprecated; an executor manages threads together"));
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
