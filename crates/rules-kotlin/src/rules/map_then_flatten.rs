use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `map { f(it) }.flatten()` builds a list of lists and then a second list from it.
/// `flatMap { f(it) }` builds only the result.
pub(crate) struct MapThenFlatten(RuleInfo);

impl MapThenFlatten {
    pub(crate) fn new() -> Self {
        Self(info(
            "map-then-flatten",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`map` is followed by `flatten`, which `flatMap` does without the list in between",
        ))
    }
}

impl Default for MapThenFlatten {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MapThenFlatten {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("flatten") || call.arg_count() != 0 {
                continue;
            }
            let Some(map) = call.receiver().and_then(Call::of) else { continue };
            if map.name() != Some("map") || map.lambdas().len() != 1 {
                continue;
            }
            cx.report(node, "`map` and `flatten` build a list of lists in between")
                .note("use `flatMap`")
                .emit();
        }
    }
}
