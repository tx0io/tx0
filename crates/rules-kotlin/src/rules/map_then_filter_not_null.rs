use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.map { parse(it) }.filterNotNull()` builds an intermediate list with the nulls in it;
/// `items.mapNotNull { parse(it) }` builds only the result.
pub(crate) struct MapThenFilterNotNull(RuleInfo);

impl MapThenFilterNotNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "map-then-filter-not-null",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`map` is followed by `filterNotNull`, which `mapNotNull` does in one pass",
        ))
    }
}

impl Default for MapThenFilterNotNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MapThenFilterNotNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("filterNotNull") || call.arg_count() != 0 {
                continue;
            }
            let Some(map) = call.receiver().and_then(Call::of) else { continue };
            if map.name() != Some("map") || map.lambdas().len() != 1 || map.receiver().is_none() {
                continue;
            }
            cx.report(call.callee, "`map { ... }.filterNotNull()` is `mapNotNull { ... }` in two passes")
                .emit();
        }
    }
}
