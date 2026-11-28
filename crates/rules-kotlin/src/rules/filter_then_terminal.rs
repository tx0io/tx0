use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.filter { it.ready }.first()` builds a new list of every match to take one;
/// `items.first { it.ready }` stops at the first. Likewise for `firstOrNull`, `last`,
/// `lastOrNull`, `single`, `singleOrNull`, `count`, `any` and `none`.
pub(crate) struct FilterThenTerminal(RuleInfo);

impl FilterThenTerminal {
    pub(crate) fn new() -> Self {
        Self(info(
            "filter-before-predicate-call",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`filter` is followed by a call that takes the same predicate itself",
        ))
    }
}

impl Default for FilterThenTerminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FilterThenTerminal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !TERMINALS.contains(&name) || call.arg_count() != 0 || !call.lambdas().is_empty() {
                continue;
            }
            let Some(filter) = call.receiver().and_then(Call::of) else { continue };
            if filter.name() != Some("filter")
                || filter.lambdas().len() != 1
                || filter.arg_count() != 0
                || filter.receiver().is_none()
            {
                continue;
            }
            cx.report(
                call.callee,
                format!("`filter {{ ... }}.{name}()` builds a list that `{name} {{ ... }}` does not need"),
            )
            .emit();
        }
    }
}

const TERMINALS: &[&str] =
    &["first", "firstOrNull", "last", "lastOrNull", "single", "singleOrNull", "count", "any", "none"];
