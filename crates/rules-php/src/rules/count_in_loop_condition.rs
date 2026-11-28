use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{CALL_EXPR, FOR_COND, FOR_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::Call;

/// `for ($i = 0; $i < count($items); $i++)`: the condition runs before every iteration, so
/// the count is computed again each time. Computing it once before the loop, or using
/// `foreach`, does the work once.
pub(crate) struct CountInLoopCondition(RuleInfo);

impl CountInLoopCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "count-in-loop-condition",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a for loop computes a count or length again in every iteration",
        ))
    }
}

impl Rule for CountInLoopCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(cond) = stmt.child(FOR_COND) else { continue };
            for call in cond.descendants().filter(|n| n.kind() == CALL_EXPR).filter_map(Call::of) {
                if matches!(call.name(), "count" | "sizeof" | "strlen" | "mb_strlen") {
                    found.push((call.node, call.name().to_owned()));
                }
            }
        }
        for (node, name) in found {
            cx.report(node, format!("`{name}` runs again before every iteration"))
                .note("compute it once before the loop")
                .emit();
        }
    }
}
