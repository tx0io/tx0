use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.filter { it.done }.size` makes a new list of the matching elements and throws it
/// away after reading its size. `items.count { it.done }` counts in place.
pub(crate) struct FilterThenSize(RuleInfo);

impl FilterThenSize {
    pub(crate) fn new() -> Self {
        Self(info(
            "filter-then-size",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`filter { }.size` builds a list only to count it, which `count { }` does without the list",
        ))
    }
}

impl Default for FilterThenSize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FilterThenSize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(DOT_EXPR) {
            if node.last_token().is_none_or(|t| token_text(t) != "size") {
                continue;
            }
            let Some(filter) = node.first_child().and_then(Call::of) else { continue };
            if filter.name() != Some("filter") || filter.lambdas().len() != 1 || filter.arg_count() != 0 {
                continue;
            }
            cx.report(node, "`filter` builds a list only to count it").note("use `count { ... }`").emit();
        }
    }
}
