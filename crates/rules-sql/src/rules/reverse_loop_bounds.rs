use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{DOT2, FOR_STMT};

use super::info;
use crate::syntax::integer;

/// `FOR i IN 10 .. 1 LOOP` never runs: the lower bound comes first, also with `REVERSE`,
/// which only changes the direction. `FOR i IN REVERSE 1 .. 10` counts down from 10.
pub(crate) struct ReverseLoopBounds(RuleInfo);

impl ReverseLoopBounds {
    pub(crate) fn new() -> Self {
        Self(info(
            "reverse-loop-bounds",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a numeric `FOR` loop has its lower bound above its upper bound, so it never runs",
        ))
    }
}

impl Default for ReverseLoopBounds {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReverseLoopBounds {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(FOR_STMT) {
            if node.child_token(DOT2).is_none() {
                continue;
            }
            let bounds: Vec<_> = node.children().take(2).collect();
            let [low, high] = bounds.as_slice() else { continue };
            let (Some(lo), Some(hi)) = (integer(*low), integer(*high)) else { continue };
            if lo > hi {
                super::report(
                    cx,
                    node,
                    format!("`{lo} .. {hi}` is empty; the lower bound comes first, also with `REVERSE`"),
                )
                .emit();
            }
        }
    }
}
