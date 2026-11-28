use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, react};
use crate::syntax::arguments;

/// `useMemo` and `useCallback` keep their value between renders only as long as the
/// dependencies listed in their second argument stay the same. Without the list, they
/// compute a new value on every render and memoize nothing.
///
/// Reported are calls of `useMemo` and `useCallback` with a single argument.
pub(crate) struct MemoWithoutDependencies(RuleInfo);

impl MemoWithoutDependencies {
    pub(crate) fn new() -> Self {
        Self(info(
            "memo-without-dependencies",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`useMemo` or `useCallback` is called without a dependency list, so it recomputes on every render",
        ))
    }
}

impl Default for MemoWithoutDependencies {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemoWithoutDependencies {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("useMemo") && !cx.text().contains("useCallback") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = react::hook(call).filter(|n| n == "useMemo" || n == "useCallback") else {
                continue;
            };
            if arguments(call).len() == 1 {
                cx.report(call, format!("`{name}` without a dependency list recomputes on every render"))
                    .emit();
            }
        }
    }
}
