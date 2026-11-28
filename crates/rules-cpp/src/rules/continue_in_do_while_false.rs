use tx0_cpp::kind::{CONTINUE_STMT, DO_STMT, FOR_RANGE_STMT, FOR_STMT, LITERAL, WHILE_STMT};

use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// In a `do`/`while (false)` block, `continue` goes to the test of the condition, which is false:
/// the block is left, not restarted. Code written as if `continue` skipped to the next round
/// behaves as `break` would.
pub(crate) struct ContinueInDoWhileFalse(RuleInfo);

impl ContinueInDoWhileFalse {
    pub(crate) fn new() -> Self {
        Self(info(
            "continue-in-do-while-false",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`continue` inside `do { ... } while (false)` jumps to the condition, which ends the loop, so it acts as `break`",
        ))
    }
}

impl Default for ContinueInDoWhileFalse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ContinueInDoWhileFalse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("continue") {
            return;
        }
        for statement in cx.nodes_of(DO_STMT) {
            let Some(condition) = statement.children().last().map(unparen) else { continue };
            if condition.kind() != LITERAL || !matches!(condition.text(), b"false" | b"0") {
                continue;
            }
            let Some(body) = statement.children().next() else { continue };
            let loops = [DO_STMT, FOR_STMT, WHILE_STMT, FOR_RANGE_STMT];
            let found = body
                .descendants()
                .filter(|n| n.kind() == CONTINUE_STMT)
                .find(|c| c.ancestors().find(|a| loops.contains(&a.kind())) == Some(statement));
            let Some(found) = found else { continue };
            cx.report(found, "`continue` here leaves the `do`/`while (false)` block, as `break` would")
                .note("write `break` if leaving is meant")
                .emit();
        }
    }
}
